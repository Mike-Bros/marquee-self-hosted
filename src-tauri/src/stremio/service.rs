use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tokio::sync::Semaphore;

use rusqlite::OptionalExtension;

use crate::db::catalog;
use crate::db::now_secs;
use crate::db::stremio::{self, StremioAddonRecord};
use crate::db::Db;
use crate::domain::ProgressSummary;
use crate::error::{AppError, AppResult};
use crate::player::{PlaybackKind, PlaybackPlan, PlaybackSubtitle, PlaybackVariant};
use crate::stremio::client::{self, ValidatedManifest};
use crate::stremio::resolve::{self, StremioStreamItem, MAX_PARALLEL_ADDONS, STREAMS_TIMEOUT_SECS};

/// One installed addon as seen over IPC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StremioAddonInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub manifest_url: String,
    pub resources: Vec<String>,
    pub types: Vec<String>,
    pub prefixes: Vec<String>,
    pub enabled: bool,
    pub installed_at: i64,
    pub updated_at: i64,
}

/// Stream query input. The WebView supplies a title id only, never a URL.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StremioStreamsInput {
    pub title_id: String,
    pub season: Option<i64>,
    pub episode: Option<i64>,
}

/// Combined stream entries across every enabled addon. Playable entries come
/// first. Handoff entries carry only an external URL for the browser.
/// Queried addons are stream capable addons that were asked. Catalog only
/// addons were skipped and never return streams.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StremioStreamsResult {
    pub video_id: String,
    pub stremio_type: String,
    pub streams: Vec<StremioStreamItem>,
    #[serde(default)]
    pub queried_addons: Vec<String>,
    #[serde(default)]
    pub catalog_only_addons: Vec<String>,
}

/// Plan input from the WebView. The addon id and the video id from a prior
/// streams call select the stream. The index picks one playable entry.
/// No URL crosses the bridge.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StremioPlanInput {
    pub addon_id: String,
    pub video_id: String,
    pub stream_index: Option<i64>,
    pub start_position_sec: Option<i64>,
}

/// Progress input from the player. The title id is the catalogue boundary id
/// and the video id carries the IMDb shape for episode lookup. The addon id
/// becomes the history source id.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StremioProgressInput {
    pub title_id: String,
    pub video_id: String,
    pub addon_id: String,
    pub event: String,
    pub position_sec: i64,
    pub duration_sec: i64,
    #[serde(default)]
    pub paused: bool,
}

/// A browser handoff resolved in Rust. The URL is validated before it opens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StremioOpenResult {
    pub url: String,
    pub display_host: String,
}

/// Fresh manifest check for one addon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StremioAddonHealth {
    pub addon_id: String,
    pub ok: bool,
    pub checked_at: i64,
    pub duration_ms: i64,
    pub message: String,
}

#[derive(Clone)]
pub struct StremioService {
    db: Db,
    version: String,
}

impl StremioService {
    pub fn new(db: Db, version: &'static str) -> Self {
        Self {
            db,
            version: version.to_string(),
        }
    }

    /// Add a user supplied addon. The manifest URL is validated, fetched and
    /// rechecked before anything is stored. No URL from the WebView is trusted.
    pub async fn add(&self, manifest_url: String) -> AppResult<StremioAddonInfo> {
        let url = client::validate_manifest_url(&manifest_url)?;
        let canonical = url.to_string();
        let manifest = client::fetch_manifest(&url, &self.version).await?;
        let now = now_secs();
        let record = record_for(&manifest, &canonical, now);
        let info = info_for(&record)?;
        self.db
            .run(move |conn| {
                if stremio::list_addons(conn)?
                    .into_iter()
                    .any(|row| row.manifest_url == canonical && row.id != record.id)
                {
                    return Err(AppError::validation("That manifest URL is already added."));
                }
                let mut stored = record.clone();
                if let Some(existing) = stremio::get_addon(conn, &stored.id)? {
                    stored.enabled = existing.enabled;
                    stored.installed_at = existing.installed_at;
                }
                stremio::upsert_addon(conn, &stored)?;
                stremio::insert_log(conn, &stored.id, "info", "The addon manifest was added.")?;
                Ok(())
            })
            .await?;
        Ok(info)
    }

    pub async fn list(&self) -> AppResult<Vec<StremioAddonInfo>> {
        let rows = self.db.run(|conn| stremio::list_addons(conn)).await?;
        rows.iter().map(info_for).collect()
    }

    pub async fn remove(&self, addon_id: String) -> AppResult<()> {
        let id = check_addon_id(&addon_id)?;
        self.db
            .run(move |conn| stremio::remove_addon(conn, &id))
            .await
    }

    pub async fn toggle(&self, addon_id: String, enabled: bool) -> AppResult<StremioAddonInfo> {
        let id = check_addon_id(&addon_id)?;
        let db = self.db.clone();
        db.run(move |conn| {
            stremio::set_enabled(conn, &id, enabled)?;
            let row = stremio::get_addon(conn, &id)?
                .ok_or_else(|| AppError::not_found("That Stremio addon is not installed."))?;
            stremio::insert_log(
                conn,
                &id,
                "info",
                if enabled {
                    "The addon was enabled."
                } else {
                    "The addon was disabled."
                },
            )?;
            info_for(&row)
        })
        .await
    }

    /// Resolve streams for a local title across every enabled addon. The title
    /// id maps to a stored IMDb id; episodes append season and episode. When
    /// no IMDb id is stored, enabled meta addons are asked for one and the
    /// result is cached. Only stream addons are queried. Catalog only addons
    /// are skipped with an info log. At most four addons run at once inside
    /// one 8 second budget. Playable entries sort first. Playable addons
    /// also upsert one addon offer each.
    pub async fn streams(&self, input: StremioStreamsInput) -> AppResult<StremioStreamsResult> {
        let title_id = input.title_id.trim().to_string();
        if title_id.is_empty() || title_id.len() > 256 {
            return Err(AppError::validation("That title id is not valid."));
        }
        let season = input.season;
        let episode = input.episode;
        let (internal_id, kind, mut imdb_id, tmdb_id) = self
            .db
            .run(move |conn| {
                let internal = catalog::resolve_title_id(conn, &title_id)?;
                let kind = stremio::title_kind(conn, internal)?;
                let imdb = stremio::imdb_id_for_title(conn, internal)?;
                let tmdb = stremio::tmdb_id_for_title(conn, internal)?;
                Ok::<_, AppError>((internal, kind, imdb, tmdb))
            })
            .await?;
        let stremio_type = resolve::stremio_type_for_title_kind(&kind)?;

        let addons: Vec<StremioAddonRecord> = self
            .db
            .run(|conn| {
                Ok(stremio::list_addons(conn)?
                    .into_iter()
                    .filter(|row| row.enabled)
                    .collect())
            })
            .await?;

        if imdb_id.is_none() {
            let found = self
                .lookup_meta_imdb(&addons, stremio_type, tmdb_id.as_deref())
                .await?;
            if let Some(imdb) = found {
                let imdb_clone = imdb.clone();
                self.db
                    .run(move |conn| stremio::cache_imdb_id(conn, internal_id, &imdb_clone))
                    .await?;
                imdb_id = Some(imdb);
            }
        }
        let Some(imdb) = imdb_id else {
            return Err(AppError::validation(
                "That title has no IMDb id yet, so no addon stream can be matched.",
            ));
        };
        let video_id = resolve::video_id_for(&imdb, stremio_type, season, episode)?;

        let (stream_addons, catalog_only_names) = split_stream_addons(&addons);
        if !catalog_only_names.is_empty() {
            let db = self.db.clone();
            let names = catalog_only_names.clone();
            let ids: Vec<String> = addons
                .iter()
                .filter(|row| !client::has_stream_resource(&resources_for(row)))
                .map(|row| row.id.clone())
                .collect();
            db.run(move |conn| {
                for (addon_id, name) in ids.iter().zip(names.iter()) {
                    let message = format!("{name} is catalog only, so it never returns streams.");
                    let _ = stremio::insert_log(conn, addon_id, "info", &message);
                }
                Ok(())
            })
            .await?;
        }
        if stream_addons.is_empty() {
            return Ok(StremioStreamsResult {
                video_id,
                stremio_type: stremio_type.to_string(),
                streams: Vec::new(),
                queried_addons: Vec::new(),
                catalog_only_addons: catalog_only_names,
            });
        }

        let http = resolve::streams_client(&self.version)?;
        let semaphore = Arc::new(Semaphore::new(MAX_PARALLEL_ADDONS));
        let jobs = stream_addons.iter().map(|addon| {
            let http = http.clone();
            let permit_source = Arc::clone(&semaphore);
            let base = client::addon_base_url(
                &reqwest::Url::parse(&addon.manifest_url).expect("stored manifest URL parses"),
            );
            let addon_id = addon.id.clone();
            let addon_name = addon.name.clone();
            let stremio_type = stremio_type.to_string();
            let video_id = video_id.clone();
            async move {
                let _permit = permit_source.acquire_owned().await.ok();
                let result =
                    resolve::fetch_addon_streams(&http, &base, &stremio_type, &video_id).await;
                (addon_id, addon_name, result)
            }
        });
        let gathered = tokio::time::timeout(
            Duration::from_secs(STREAMS_TIMEOUT_SECS),
            futures_util::future::join_all(jobs),
        )
        .await
        .map_err(|_| {
            AppError::new(
                crate::error::ErrorCode::NetworkTimeout,
                "The addons did not answer in time.",
            )
        })?;

        let mut streams = Vec::new();
        let mut failures = Vec::new();
        for (addon_id, addon_name, result) in gathered {
            match result {
                Ok(body) => {
                    streams.extend(resolve::map_stream_response(&addon_id, &addon_name, &body));
                }
                Err(error) => failures.push((addon_id, error.message.clone())),
            }
        }
        resolve::sort_streams(&mut streams);

        if !failures.is_empty() {
            let db = self.db.clone();
            db.run(move |conn| {
                for (addon_id, reason) in &failures {
                    let _ = stremio::insert_log(conn, addon_id, "warn", reason);
                }
                Ok(())
            })
            .await?;
        }

        // One offer row per addon with at least one playable stream. The
        // provider slug is the addon id and the monetization is addon.
        let playable_addons: Vec<(String, String)> = {
            use std::collections::{HashMap, HashSet};
            let mut names: HashMap<String, String> = HashMap::new();
            for addon in &stream_addons {
                names.insert(addon.id.clone(), addon.name.clone());
            }
            let mut seen = HashSet::new();
            let mut out = Vec::new();
            for item in streams.iter().filter(|item| item.playable) {
                if seen.insert(item.addon_id.clone()) {
                    let name = names
                        .get(&item.addon_id)
                        .cloned()
                        .unwrap_or_else(|| item.addon_id.clone());
                    out.push((item.addon_id.clone(), name));
                }
            }
            out
        };
        if !playable_addons.is_empty() {
            let db = self.db.clone();
            db.run(move |conn| {
                let region = crate::db::settings::load(conn)?.region;
                let episode_row = if season.is_some() || episode.is_some() {
                    match (season, episode) {
                        (Some(s), Some(e)) => {
                            stremio::episode_row_for(conn, internal_id, s, e)?.map(|(id, _)| id)
                        }
                        _ => None,
                    }
                } else {
                    None
                };
                let episode_id = episode_row.unwrap_or(0);
                let now = now_secs();
                for (addon_id, addon_name) in &playable_addons {
                    let provider_id =
                        stremio::upsert_addon_provider(conn, addon_id, addon_name, now)?;
                    stremio::upsert_addon_offer(
                        conn,
                        internal_id,
                        episode_id,
                        &region,
                        provider_id,
                        addon_id,
                        now,
                    )?;
                }
                Ok(())
            })
            .await?;
        }

        Ok(StremioStreamsResult {
            video_id,
            stremio_type: stremio_type.to_string(),
            streams,
            queried_addons: stream_addons.iter().map(|row| row.id.clone()).collect(),
            catalog_only_addons: catalog_only_names,
        })
    }

    async fn lookup_meta_imdb(
        &self,
        addons: &[StremioAddonRecord],
        stremio_type: &str,
        tmdb_id: Option<&str>,
    ) -> AppResult<Option<String>> {
        let mut meta_addons = Vec::new();
        for addon in addons {
            if client::has_meta_resource(&resources_for(addon)) {
                meta_addons.push(addon.clone());
            }
        }
        if meta_addons.is_empty() {
            return Ok(None);
        }
        let mut candidates = Vec::new();
        if let Some(tmdb) = tmdb_id.map(str::trim).filter(|value| !value.is_empty()) {
            candidates.push(format!("tmdb:{tmdb}"));
        }
        if candidates.is_empty() {
            return Ok(None);
        }
        let http = client::meta_client(&self.version)?;
        for addon in meta_addons {
            let Ok(base_url) =
                reqwest::Url::parse(&addon.manifest_url).map(|url| client::addon_base_url(&url))
            else {
                continue;
            };
            for candidate in &candidates {
                if let Ok(body) =
                    client::fetch_meta_json(&http, &base_url, stremio_type, candidate).await
                {
                    if let Some(imdb) = client::parse_meta_imdb_id(&body) {
                        return Ok(Some(imdb));
                    }
                }
            }
        }
        Ok(None)
    }

    /// Re-fetch the stored manifest and report whether the addon answers.
    /// A failure returns ok false, never an error, unless the id is unknown.
    pub async fn health(&self, addon_id: String) -> AppResult<StremioAddonHealth> {
        let id = check_addon_id(&addon_id)?;
        let row = self
            .db
            .run(move |conn| stremio::get_addon(conn, &id))
            .await?
            .ok_or_else(|| AppError::not_found("That Stremio addon is not installed."))?;
        let url = client::validate_manifest_url(&row.manifest_url)
            .map_err(|_| AppError::extension_invalid("The stored manifest URL is not usable."))?;
        let started = Instant::now();
        let outcome = client::fetch_manifest(&url, &self.version).await;
        let duration_ms = started.elapsed().as_millis().min(i64::MAX as u128) as i64;
        let checked_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|value| value.as_secs() as i64)
            .unwrap_or_default();
        let (ok, message) = match outcome {
            Ok(_) => (
                true,
                "The addon answered with a valid manifest.".to_string(),
            ),
            Err(error) => (false, error.message.clone()),
        };
        let level = if ok { "info" } else { "error" };
        let logged = message.clone();
        let addon = row.id.clone();
        self.db
            .run(move |conn| stremio::insert_log(conn, &addon, level, &logged))
            .await?;
        Ok(StremioAddonHealth {
            addon_id: row.id,
            ok,
            checked_at,
            duration_ms,
            message,
        })
    }

    /// Validate one handoff URL for an installed addon. The caller opens the
    /// returned URL in the browser. Playable media never passes through here.
    pub async fn open_handoff(
        &self,
        addon_id: String,
        external_url: String,
    ) -> AppResult<StremioOpenResult> {
        let id = check_addon_id(&addon_id)?;
        let row = self
            .db
            .run(move |conn| stremio::get_addon(conn, &id))
            .await?
            .ok_or_else(|| AppError::not_found("That Stremio addon is not installed."))?;
        if !row.enabled {
            return Err(AppError::extension_disabled());
        }
        let url = resolve::validate_handoff_url(&external_url).map_err(|_| {
            AppError::extension_denied("That addon link is not a public https link.")
        })?;
        let display = url.host_str().unwrap_or_default().to_string();
        if display.is_empty() {
            return Err(AppError::extension_invalid("That addon link has no host."));
        }
        Ok(StremioOpenResult {
            url: url.to_string(),
            display_host: display,
        })
    }

    /// Build a playback plan from an addon id and a stream index. The streams
    /// are reloaded for the video id, the index is picked, and the playable
    /// URL is validated again. No URL from the WebView is trusted.
    pub async fn plan(&self, input: StremioPlanInput) -> AppResult<PlaybackPlan> {
        let addon_id = check_addon_id(&input.addon_id)?;
        let (imdb, season_opt, episode_opt) = resolve::parse_video_id(&input.video_id)?;
        let video_id = input.video_id.trim().to_string();
        let index = input.stream_index.unwrap_or(0).clamp(0, 200);
        let start_position = input
            .start_position_sec
            .map(|value| value.clamp(0, 100 * 60 * 60));

        let row = self
            .db
            .run({
                let addon_id = addon_id.clone();
                move |conn| stremio::get_addon(conn, &addon_id)
            })
            .await?
            .ok_or_else(|| AppError::not_found("That Stremio addon is not installed."))?;
        if !row.enabled {
            return Err(AppError::extension_disabled());
        }
        let manifest_url = row.manifest_url.clone();
        let addon_name = row.name.clone();

        let imdb_lookup = imdb.clone();
        let (internal_id, kind, boundary, title, year, runtime_sec, episode_row) = self
            .db
            .run(move |conn| {
                let internal =
                    stremio::title_id_for_imdb(conn, &imdb_lookup)?.ok_or_else(|| {
                        AppError::not_found("That title is not in the local catalogue yet.")
                    })?;
                let kind = stremio::title_kind(conn, internal)?;
                let boundary = stremio::boundary_id_for_title(conn, internal)?;
                let (title, year, runtime_min, _) = stremio::title_meta(conn, internal)?;
                let episode_row = match (season_opt, episode_opt) {
                    (Some(s), Some(e)) => stremio::episode_row_for(conn, internal, s, e)?,
                    _ => None,
                };
                Ok::<_, AppError>((
                    internal,
                    kind,
                    boundary,
                    title,
                    year,
                    runtime_min * 60,
                    episode_row,
                ))
            })
            .await?;
        let stremio_type = resolve::stremio_type_for_title_kind(&kind)?;
        // The stored video id must match the title kind. Films use a bare id.
        // Series use the season and episode shape.
        let expected = resolve::video_id_for(&imdb, stremio_type, season_opt, episode_opt)?;
        if expected != video_id {
            return Err(AppError::validation("That Stremio video id is not valid."));
        }

        let base =
            client::addon_base_url(&reqwest::Url::parse(&manifest_url).map_err(|_| {
                AppError::extension_invalid("The stored manifest URL is not usable.")
            })?);
        let http = resolve::streams_client(&self.version)?;
        let body = resolve::fetch_addon_streams(&http, &base, stremio_type, &video_id).await?;
        let mut items = resolve::map_stream_response(&addon_id, &addon_name, &body);
        items.retain(|item| item.playable);
        resolve::sort_streams(&mut items);
        if items.is_empty() {
            return Err(AppError::playback_rejected(
                "That addon has no playable file for this title.",
            ));
        }
        let picked = items
            .get(index as usize)
            .ok_or_else(|| AppError::validation("That addon stream index is not valid."))?;
        let raw_url = picked.url.clone().ok_or_else(|| {
            AppError::playback_rejected("That addon stream has no playable file.")
        })?;
        let (parsed, stream_kind) = resolve::validate_playable_url(&raw_url)?;
        if parsed.to_string().len() > 2048 {
            return Err(AppError::playback_rejected(
                "That addon stream link is too long.",
            ));
        }
        let playback_kind = match stream_kind {
            resolve::StremioStreamKind::Mp4 => PlaybackKind::Mp4,
            resolve::StremioStreamKind::Webm => PlaybackKind::Webm,
            resolve::StremioStreamKind::Hls => PlaybackKind::Hls,
        };
        let manifest_host = reqwest::Url::parse(&manifest_url)
            .ok()
            .and_then(|url| url.host_str().map(str::to_string))
            .unwrap_or_default();
        let source_page = if manifest_host.is_empty() {
            manifest_url.clone()
        } else {
            format!("https://{manifest_host}/")
        };
        let variant_label = {
            let name = picked.name.trim();
            if !name.is_empty() {
                name.chars().take(64).collect::<String>()
            } else {
                format!("{:?}", stream_kind).to_uppercase()
            }
        };
        let variant_id = format!("stremio-{index}");
        let variant = PlaybackVariant {
            id: variant_id.clone(),
            label: variant_label,
            url: parsed.to_string(),
            kind: playback_kind,
            decoder: crate::player::PlaybackDecoder::Web,
            format: None,
            native_session_id: None,
            height: None,
            bitrate: None,
        };
        let subtitles: Vec<PlaybackSubtitle> = picked
            .subtitles
            .iter()
            .filter_map(|subtitle| {
                if resolve::validate_handoff_url(&subtitle.url).is_err() {
                    return None;
                }
                let language = if subtitle.lang.trim().is_empty() {
                    "und".to_string()
                } else {
                    subtitle.lang.trim().to_ascii_lowercase()
                };
                Some(PlaybackSubtitle {
                    id: subtitle.id.clone(),
                    language,
                    label: subtitle.label.clone(),
                    url: subtitle.url.clone(),
                    burn_in: false,
                })
            })
            .take(8)
            .collect();
        let duration_sec = episode_row.map(|(_, secs)| secs).unwrap_or(runtime_sec);
        let resume =
            self.db
                .run(move |conn| {
                    let episode_id = episode_row.map(|(id, _)| id).unwrap_or(0);
                    let stored: Option<(i64, i64, i64)> = conn
                        .query_row(
                            "SELECT position_sec, duration_sec, completed FROM playback_state
                          WHERE title_id = ?1 AND episode_id = ?2",
                            rusqlite::params![internal_id, episode_id],
                            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                        )
                        .optional()?;
                    Ok::<_, AppError>(stored.map(|(position, duration, completed)| {
                        (position, duration, completed == 1)
                    }))
                })
                .await?;
        let resume_position_sec = match start_position {
            Some(value) => {
                let duration = if duration_sec > 0 {
                    duration_sec
                } else {
                    value.max(1)
                };
                if value > 4 && (duration <= 0 || (value as f64) < (duration as f64) * 0.95) {
                    Some(value)
                } else if value == 0 {
                    Some(0)
                } else {
                    None
                }
            }
            None => resume.and_then(|(position, duration, completed)| {
                if completed {
                    return None;
                }
                let total = if duration > 0 { duration } else { duration_sec };
                if position > 4 && (total <= 0 || (position as f64) < (total as f64) * 0.95) {
                    Some(position)
                } else {
                    None
                }
            }),
        };
        let resume_position_sec = resume_position_sec
            .filter(|value| *value >= 0)
            .filter(|value| {
                if *value == 0 {
                    return false;
                }
                true
            });

        Ok(PlaybackPlan {
            title_id: boundary,
            title,
            year,
            url: parsed.to_string(),
            kind: playback_kind,
            variants: vec![variant],
            default_variant_id: variant_id,
            duration_sec,
            poster: String::new(),
            subtitles,
            headers: Vec::new(),
            license_label: format!("{addon_name} · Addon stream"),
            license_url: String::new(),
            source_page,
            source_name: addon_id,
            play_session_id: None,
            media_source_id: None,
            item_id: Some(video_id),
            server_id: None,
            resume_position_sec,
        })
    }

    /// Save Stremio progress with origin player. Films complete at 90 percent
    /// and episodes at 80 percent. The history row keeps the addon id.
    pub async fn progress(&self, input: StremioProgressInput) -> AppResult<ProgressSummary> {
        let event = input.event.trim().to_string();
        if event != "playing" && event != "progress" && event != "stopped" {
            return Err(AppError::media_playback_rejected(
                "The playback event must be playing, progress or stopped.",
            ));
        }
        let _ = input.paused;
        let title_boundary = input.title_id.trim().to_string();
        if title_boundary.is_empty() || title_boundary.len() > 256 {
            return Err(AppError::validation("That title id is not valid."));
        }
        let addon_id = check_addon_id(&input.addon_id)?;
        let (imdb, season_opt, episode_opt) = resolve::parse_video_id(&input.video_id)?;
        let position = input.position_sec.clamp(0, 100 * 60 * 60);
        let duration = input.duration_sec.clamp(0, 100 * 60 * 60);
        let played_hint =
            duration > 0 && position.saturating_mul(100) >= duration.saturating_mul(90);

        let db = self.db.clone();
        db.run(move |conn| {
            let internal = catalog::resolve_title_id(conn, &title_boundary)?;
            let stored_imdb = stremio::imdb_id_for_title(conn, internal)?;
            if stored_imdb.as_deref() != Some(imdb.as_str()) {
                return Err(AppError::validation(
                    "That video does not belong to this title.",
                ));
            }
            let addon = stremio::get_addon(conn, &addon_id)?
                .ok_or_else(|| AppError::not_found("That Stremio addon is not installed."))?;
            let _ = addon;
            let episode_id = match (season_opt, episode_opt) {
                (Some(s), Some(e)) => stremio::episode_row_for(conn, internal, s, e)?
                    .map(|(id, _)| id)
                    .unwrap_or(0),
                _ => 0,
            };
            // Newest wins. The row is replaced on conflict.
            let completed = if event == "stopped" && played_hint {
                Some(true)
            } else {
                None
            };
            stremio::stremio_progress_set(
                conn, internal, episode_id, position, duration, completed, &addon_id,
            )
        })
        .await
    }
}

fn check_addon_id(value: &str) -> AppResult<String> {
    let trimmed = value.trim().to_string();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return Err(AppError::validation("That addon id is not valid."));
    }
    Ok(trimmed)
}

fn resources_for(row: &StremioAddonRecord) -> Vec<String> {
    serde_json::from_str(&row.resources_json).unwrap_or_else(|_| Vec::new())
}

fn split_stream_addons(addons: &[StremioAddonRecord]) -> (Vec<StremioAddonRecord>, Vec<String>) {
    let mut stream = Vec::new();
    let mut catalog_only = Vec::new();
    for addon in addons {
        if client::has_stream_resource(&resources_for(addon)) {
            stream.push(addon.clone());
        } else {
            catalog_only.push(addon.name.clone());
        }
    }
    (stream, catalog_only)
}

fn record_for(manifest: &ValidatedManifest, manifest_url: &str, now: i64) -> StremioAddonRecord {
    StremioAddonRecord {
        id: manifest.id.clone(),
        manifest_url: manifest_url.to_string(),
        name: manifest.name.clone(),
        version: manifest.version.clone(),
        manifest_json: manifest.raw_json.clone(),
        resources_json: serde_json::to_string(&manifest.resources)
            .unwrap_or_else(|_| "[]".to_string()),
        types_json: serde_json::to_string(&manifest.types).unwrap_or_else(|_| "[]".to_string()),
        prefixes_json: serde_json::to_string(&manifest.prefixes)
            .unwrap_or_else(|_| "[]".to_string()),
        enabled: true,
        installed_at: now,
        updated_at: now,
    }
}

fn info_for(row: &StremioAddonRecord) -> AppResult<StremioAddonInfo> {
    let resources: Vec<String> = serde_json::from_str(&row.resources_json)
        .map_err(|_| AppError::internal("A stored addon row could not be read."))?;
    let types: Vec<String> = serde_json::from_str(&row.types_json)
        .map_err(|_| AppError::internal("A stored addon row could not be read."))?;
    let prefixes: Vec<String> = serde_json::from_str(&row.prefixes_json)
        .map_err(|_| AppError::internal("A stored addon row could not be read."))?;
    Ok(StremioAddonInfo {
        id: row.id.clone(),
        name: row.name.clone(),
        version: row.version.clone(),
        manifest_url: row.manifest_url.clone(),
        resources,
        types,
        prefixes,
        enabled: row.enabled,
        installed_at: row.installed_at,
        updated_at: row.updated_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addon_row(id: &str, name: &str, resources: &str) -> StremioAddonRecord {
        StremioAddonRecord {
            id: id.to_string(),
            manifest_url: "https://addons.example.com/manifest.json".to_string(),
            name: name.to_string(),
            version: "1.0.0".to_string(),
            manifest_json: "{}".to_string(),
            resources_json: resources.to_string(),
            types_json: "[\"movie\"]".to_string(),
            prefixes_json: "[\"tt\"]".to_string(),
            enabled: true,
            installed_at: 100,
            updated_at: 100,
        }
    }

    #[test]
    fn streams_skips_catalog_only() {
        let addons = vec![
            addon_row(
                "com.example.catalog",
                "Example Catalog",
                "[\"catalog\", \"meta\"]",
            ),
            addon_row("com.example.streams", "Example Streams", "[\"stream\"]"),
        ];
        let (stream, catalog_only) = split_stream_addons(&addons);
        assert_eq!(stream.len(), 1);
        assert_eq!(stream[0].id, "com.example.streams");
        assert_eq!(catalog_only, vec!["Example Catalog".to_string()]);
    }
}
