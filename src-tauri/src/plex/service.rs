use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use url::Url;

use crate::db::media::{MediaPlaybackRecord, MediaServerRecord};
use crate::db::now_secs;
use crate::domain::{parse_media_item_id_for, MediaItemDto, MediaItemPage, MediaServerBrowseInput};
use crate::error::{AppError, AppResult};
use crate::player::{
    FormatConfidence, PlaybackDecoder, PlaybackFormatHint, PlaybackKind, PlaybackPlan,
    PlaybackSubtitle, PlaybackVariant,
};
use crate::plex::client::{
    build_image_url, plex_image_path_allowed, plex_media_path_allowed, plex_subtitle_path_allowed,
    plex_web_url, safe_burn_in_stream_id, section_item, PlexClient, PlexPlaybackItem,
    PlexPlaybackMedia, PlexPlaybackPart, PlexPlaybackStream, PlexSection,
};

pub const LIBRARY_PAGE_TTL_SECS: u64 = 30;
const IMAGE_SUBTITLE_CODECS: &[&str] = &[
    "pgs",
    "pgssub",
    "vobsub",
    "dvdsub",
    "dvd_subtitle",
    "hdmv_pgs_subtitle",
    "dvb_subtitle",
    "xsub",
];

/// Optional overrides for one Plex playback plan. Subtitle stream ids are the
/// numeric Plex stream ids from the selected part. A burn-in request always
/// resolves to an HLS transcode, even when the item could direct play.
#[derive(Debug, Clone, Copy, Default)]
pub struct PlexPlaybackOptions<'a> {
    pub burn_in_stream_id: Option<&'a str>,
    pub start_position_sec: Option<i64>,
    /// Skip direct and native play and ask the server for one transcode. The
    /// player sets this once after the native surface fails.
    pub force_transcode: bool,
}

#[derive(Clone)]
struct PartTarget<'a> {
    media_index: usize,
    part_index: usize,
    media: &'a PlexPlaybackMedia,
    part: &'a PlexPlaybackPart,
    container: String,
}

#[derive(Debug, Clone)]
pub struct PlexHealth {
    pub server_name: String,
    pub version: String,
    pub movie_libraries: i64,
    pub show_libraries: i64,
    pub checked_at: i64,
}

struct PageEntry {
    inserted: Instant,
    page: MediaItemPage,
}

struct SectionEntry {
    inserted: Instant,
    sections: Vec<PlexSection>,
}

pub struct PlexService {
    pages: Mutex<HashMap<String, PageEntry>>,
    sections: Mutex<HashMap<String, SectionEntry>>,
    /// PIN ids started through the web surface, bound to the tenant that
    /// started them. `plex_pin_complete` may only spend a PIN registered for
    /// the caller's tenant, and spending removes it. The desktop build has
    /// one user and never registers a PIN here.
    pending_pins: Mutex<HashMap<String, (String, Instant)>>,
    /// Optional Plex auth base override. Production leaves this empty and the
    /// auth client talks to plex.tv; tests point it at a loopback mock.
    auth_base: Mutex<Option<Url>>,
}

impl Default for PlexService {
    fn default() -> Self {
        Self::new()
    }
}

impl PlexService {
    pub fn new() -> Self {
        Self {
            pages: Mutex::new(HashMap::new()),
            sections: Mutex::new(HashMap::new()),
            pending_pins: Mutex::new(HashMap::new()),
            auth_base: Mutex::new(None),
        }
    }

    /// The Plex sign-in client for this service. It talks to plex.tv unless a
    /// test installed a loopback auth base.
    pub fn auth_client(&self, version: &str) -> AppResult<crate::plex::auth::PlexAuthClient> {
        let base = self.auth_base.lock().ok().and_then(|base| base.clone());
        match base {
            Some(base) => crate::plex::auth::PlexAuthClient::with_base(base, version),
            None => crate::plex::auth::PlexAuthClient::new(version),
        }
    }

    /// Point the sign-in client at a mock auth server. Test use only: the
    /// production server never calls this, and the value lives in memory.
    pub fn set_auth_base_for_test(&self, base: Url) {
        if let Ok(mut slot) = self.auth_base.lock() {
            *slot = Some(base);
        }
    }

    /// Remember one started PIN for its owning tenant.
    pub fn register_pin(&self, owner: &str, pin_id: &str) {
        if let Ok(mut pins) = self.pending_pins.lock() {
            let now = Instant::now();
            pins.retain(|_, (_, started)| now.duration_since(*started) < Duration::from_secs(300));
            pins.insert(pin_id.to_string(), (owner.to_string(), now));
        }
    }

    /// Spend one PIN for its owning tenant. True only when the PIN is known,
    /// unexpired and registered to this owner. A matching spend removes the
    /// entry, so a PIN can be completed at most once; another tenant's probe
    /// removes nothing and does not disturb the owner's pending PIN.
    pub fn consume_pin(&self, owner: &str, pin_id: &str) -> bool {
        let Ok(mut pins) = self.pending_pins.lock() else {
            return false;
        };
        let Some((pin_owner, started)) = pins.get(pin_id) else {
            return false;
        };
        if *pin_owner != owner {
            return false;
        }
        let fresh = started.elapsed() < Duration::from_secs(300);
        pins.remove(pin_id);
        fresh
    }

    pub fn invalidate(&self, server_id: &str) {
        if let Ok(mut pages) = self.pages.lock() {
            pages.retain(|key, _| !key.starts_with(&format!("{server_id}|")));
        }
        if let Ok(mut sections) = self.sections.lock() {
            sections.remove(server_id);
        }
    }

    pub async fn test_connection(
        &self,
        server: &MediaServerRecord,
        token: &str,
        version: &str,
    ) -> AppResult<PlexHealth> {
        let client = client_for(server, version)?;
        let info = client.server_info(token).await?;
        let sections = client.sections(token).await?;
        if !server.user_id.is_empty() && info.machine_id != server.user_id {
            return Err(AppError::media_server_auth(
                "The stored Plex token belongs to another server. Connect the server again.",
            ));
        }
        let movie_libraries = sections
            .iter()
            .filter(|section| section.section_type == "movie")
            .count() as i64;
        let show_libraries = sections
            .iter()
            .filter(|section| section.section_type == "show")
            .count() as i64;
        self.store_sections(&server.id, sections);
        Ok(PlexHealth {
            server_name: info.name,
            version: info.version,
            movie_libraries,
            show_libraries,
            checked_at: now_secs(),
        })
    }

    pub async fn browse(
        &self,
        server: &MediaServerRecord,
        token: &str,
        input: &MediaServerBrowseInput,
        version: &str,
    ) -> AppResult<MediaItemPage> {
        let page = input.page.unwrap_or(1).clamp(1, 500);
        let per_page = input.per_page.unwrap_or(40).clamp(1, 100);
        let parent_id = input
            .parent_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(|value| parse_media_item_id_for("plex", &server.id, value).to_string());
        let query = input
            .query
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        if let Some(query) = query.as_deref() {
            if query.len() > 200 {
                return Err(AppError::media_server_invalid(
                    "Plex searches are limited to 200 characters.",
                ));
            }
        }

        let start = (page - 1) * per_page;
        let key = format!(
            "{}|{}|{}|{}|{}",
            server.id,
            parent_id.as_deref().unwrap_or_default(),
            query.as_deref().unwrap_or_default(),
            page,
            per_page
        );
        if let Some(cached) = self.cached_page(&key) {
            return Ok(cached);
        }

        let client = client_for(server, version)?;
        if let Some(query) = query.as_deref() {
            // Plex limits the search per hub, not by global page. Read the
            // largest page it supports and paginate the flattened result here.
            let raw = client.search(token, query, 100).await?;
            let start_index = start.min(raw.items.len() as i64) as usize;
            let end_index = (start + per_page).min(raw.items.len() as i64) as usize;
            let result = MediaItemPage {
                server_id: server.id.clone(),
                parent_id: None,
                parent: None,
                items: raw.items[start_index..end_index].to_vec(),
                page,
                has_next: start + per_page < raw.total,
                total: raw.total,
                source: "Plex".to_string(),
                stale: false,
                fetched_at: now_secs(),
            };
            self.store_page(key, result.clone());
            return Ok(result);
        }
        let sections = self.sections(server, token, version).await?;

        let (parent, items, total) = match parent_id.as_deref() {
            None => {
                let items = sections
                    .iter()
                    .map(|section| section_item(&server.id, section))
                    .collect::<Vec<_>>();
                let total = items.len() as i64;
                (None, items, total)
            }
            Some(item_id) => {
                if let Some(section) = sections.iter().find(|section| section.key == item_id) {
                    let parent = section_item(&server.id, section);
                    let raw = client
                        .section_items(token, section, start, per_page)
                        .await?;
                    (Some(parent), raw.items, raw.total)
                } else {
                    let parent = client.metadata(token, item_id).await?;
                    let items = match parent.kind.as_str() {
                        "series" => client.all_leaves(token, &parent.item_id).await?,
                        "season" => client.children(token, &parent.item_id, "episode").await?,
                        _ => Vec::new(),
                    };
                    let total = items.len() as i64;
                    let start_index = start.min(items.len() as i64) as usize;
                    let end_index = (start + per_page).min(items.len() as i64) as usize;
                    (Some(parent), items[start_index..end_index].to_vec(), total)
                }
            }
        };

        let result = MediaItemPage {
            server_id: server.id.clone(),
            parent_id,
            parent,
            items,
            page,
            has_next: start + per_page < total,
            total,
            source: "Plex".to_string(),
            stale: false,
            fetched_at: now_secs(),
        };
        self.store_page(key, result.clone());
        Ok(result)
    }

    /// Resolve one Plex playback plan. A direct-play part is chosen first. A
    /// burn-in subtitle request, or a part outside the browser matrix, resolves
    /// to an HLS transcode. The returned URL points at the loopback proxy,
    /// never at the server and never carries the Plex token.
    #[allow(clippy::too_many_arguments)]
    pub async fn playback_plan(
        &self,
        server: &MediaServerRecord,
        token: &str,
        item_id: &str,
        proxy_base: &str,
        local_playback: Option<&MediaPlaybackRecord>,
        _default_quality: &str,
        version: &str,
        options: PlexPlaybackOptions<'_>,
    ) -> AppResult<PlaybackPlan> {
        let base_url = Url::parse(&server.base_url)
            .map_err(|_| AppError::media_server_invalid("The stored Plex address is invalid."))?;
        let client = client_for(server, version)?;
        let item_id = crate::domain::parse_media_item_id(&server.id, item_id).to_string();
        let item = client.playback_metadata(token, &item_id).await?;
        let web_url = plex_web_url(&server.base_url, &server.user_id, &item.rating_key)?;

        let poster = build_image_url(&base_url, &item.rating_key, item.thumb.as_deref(), 300)
            .and_then(|direct| proxy_media_url(proxy_base, &base_url, &direct))
            .unwrap_or_default();

        let start_position_sec = options
            .start_position_sec
            .map(|position| position.clamp(0, 100 * 60 * 60));
        let direct_part = select_direct_part(&item);

        // A burn-in subtitle always needs the server transcoder, even for a
        // file that could direct play. A forced transcode is the one-time
        // fallback after the native surface fails.
        if options.burn_in_stream_id.is_some() || options.force_transcode {
            return self
                .transcode_plan(
                    &item,
                    proxy_base,
                    local_playback,
                    &poster,
                    web_url,
                    server,
                    &client,
                    token,
                    options.burn_in_stream_id,
                    start_position_sec,
                    direct_part.as_ref(),
                )
                .await;
        }

        // A part the WebView matrix accepts stays on the existing HTML5 path.
        if direct_part.is_none() {
            if let Some(selected) = select_native_part(&item) {
                return Self::native_direct_plan(
                    &item,
                    selected,
                    proxy_base,
                    local_playback,
                    &poster,
                    web_url,
                    server,
                    start_position_sec,
                );
            }
            return self
                .transcode_plan(
                    &item,
                    proxy_base,
                    local_playback,
                    &poster,
                    web_url,
                    server,
                    &client,
                    token,
                    options.burn_in_stream_id,
                    start_position_sec,
                    None,
                )
                .await;
        }

        let selected = direct_part.expect("direct part");
        apply_part_subtitle(&client, token, selected.part, None, start_position_sec).await?;
        let part_id = if selected.part.id.is_empty() {
            selected.media.id.clone()
        } else {
            selected.part.id.clone()
        };
        if part_id.is_empty() {
            return Err(AppError::media_playback_failed(
                "Plex did not return a usable direct-play part id.",
            ));
        }
        let key = selected.part.key.trim_start_matches('/');
        if !plex_media_path_allowed(key) {
            return Err(AppError::media_playback_failed(
                "Plex returned a media path that Marquee cannot proxy.",
            ));
        }
        let url = format!("{proxy_base}/{key}");
        let duration_sec = duration_sec(&item, selected.media, selected.part);
        let kind = if selected.container == "webm" {
            PlaybackKind::Webm
        } else {
            PlaybackKind::Mp4
        };
        let variant = PlaybackVariant {
            id: part_id.clone(),
            label: "Source".to_string(),
            url: url.clone(),
            kind,
            decoder: PlaybackDecoder::Web,
            format: Some(format_hint(&selected)),
            native_session_id: None,
            height: selected
                .part
                .streams
                .iter()
                .find(|stream| stream.stream_type == Some(1))
                .and_then(|stream| stream.height)
                .or(selected.media.height),
            bitrate: selected.media.bitrate.or_else(|| {
                selected
                    .part
                    .streams
                    .iter()
                    .find(|stream| stream.stream_type == Some(1))
                    .and_then(|stream| stream.bitrate)
            }),
        };
        let resume_position_sec =
            start_position_sec.or_else(|| choose_resume(local_playback, &item, duration_sec));
        let subtitles = subtitle_tracks(proxy_base, &selected.part.streams);
        let episode_label = if item.kind == "episode" {
            item.grandparent_title.as_ref().map(|show| {
                let code = match (item.season, item.episode) {
                    (Some(season), Some(episode)) => format!(" · S{season} E{episode}"),
                    _ => String::new(),
                };
                format!("{show}{code} · Direct play · {}", server.name)
            })
        } else {
            None
        };

        Ok(PlaybackPlan {
            title_id: crate::domain::media_item_boundary_id("plex", &server.id, &item.rating_key),
            title: item.title.clone(),
            year: item.year.unwrap_or(0),
            url,
            kind,
            variants: vec![variant],
            default_variant_id: part_id,
            duration_sec,
            poster,
            subtitles,
            headers: Vec::new(),
            license_label: episode_label
                .unwrap_or_else(|| format!("{} · Direct play", server.name)),
            license_url: String::new(),
            source_page: web_url,
            source_name: "Plex".to_string(),
            play_session_id: None,
            media_source_id: None,
            item_id: Some(item.rating_key.clone()),
            server_id: Some(server.id.clone()),
            resume_position_sec,
        })
    }

    /// Build a direct plan for a part the WebView cannot decode. The variant
    /// carries the native decoder and the loopback URL. The opaque native
    /// session id is attached by the playback command, which owns the session
    /// map, never by the WebView.
    #[allow(clippy::too_many_arguments)]
    fn native_direct_plan(
        item: &PlexPlaybackItem,
        selected: PartTarget<'_>,
        proxy_base: &str,
        local_playback: Option<&MediaPlaybackRecord>,
        poster: &str,
        web_url: String,
        server: &MediaServerRecord,
        start_position_sec: Option<i64>,
    ) -> AppResult<PlaybackPlan> {
        let part_id = if selected.part.id.is_empty() {
            selected.media.id.clone()
        } else {
            selected.part.id.clone()
        };
        if part_id.is_empty() {
            return Err(AppError::media_playback_failed(
                "Plex did not return a usable direct-play part id.",
            ));
        }
        let key = selected.part.key.trim_start_matches('/');
        if !plex_media_path_allowed(key) {
            return Err(AppError::media_playback_failed(
                "Plex returned a media path that Marquee cannot proxy.",
            ));
        }
        let url = format!("{proxy_base}/{key}");
        let duration_sec = duration_sec(item, selected.media, selected.part);
        let kind = kind_for_container(&selected.container);
        let height = selected
            .part
            .streams
            .iter()
            .find(|stream| stream.stream_type == Some(1))
            .and_then(|stream| stream.height)
            .or(selected.media.height);
        let bitrate = selected.media.bitrate.or_else(|| {
            selected
                .part
                .streams
                .iter()
                .find(|stream| stream.stream_type == Some(1))
                .and_then(|stream| stream.bitrate)
        });
        let variant = PlaybackVariant {
            id: part_id.clone(),
            label: "Source".to_string(),
            url: url.clone(),
            kind,
            decoder: PlaybackDecoder::Native,
            format: Some(format_hint(&selected)),
            native_session_id: None,
            height,
            bitrate,
        };
        let resume_position_sec =
            start_position_sec.or_else(|| choose_resume(local_playback, item, duration_sec));
        let subtitles = subtitle_tracks(proxy_base, &selected.part.streams);
        let episode_label = if item.kind == "episode" {
            item.grandparent_title.as_ref().map(|show| {
                let code = match (item.season, item.episode) {
                    (Some(season), Some(episode)) => format!(" · S{season} E{episode}"),
                    _ => String::new(),
                };
                format!("{show}{code} · Native play · {}", server.name)
            })
        } else {
            None
        };

        Ok(PlaybackPlan {
            title_id: crate::domain::media_item_boundary_id("plex", &server.id, &item.rating_key),
            title: item.title.clone(),
            year: item.year.unwrap_or(0),
            url,
            kind,
            variants: vec![variant],
            default_variant_id: part_id,
            duration_sec,
            poster: poster.to_string(),
            subtitles,
            headers: Vec::new(),
            license_label: episode_label
                .unwrap_or_else(|| format!("{} · Native play", server.name)),
            license_url: String::new(),
            source_page: web_url,
            source_name: "Plex".to_string(),
            play_session_id: None,
            media_source_id: None,
            item_id: Some(item.rating_key.clone()),
            server_id: Some(server.id.clone()),
            resume_position_sec,
        })
    }

    /// Build a Plex universal transcode plan for a file that cannot direct play
    /// or for a requested image subtitle burn-in. The URL points at the loopback
    /// proxy and carries a random session id, not the Plex token. A failed
    /// playlist start becomes `PLEX_TRANSCODE_FAILED` with the token-free web
    /// item page.
    #[allow(clippy::too_many_arguments)]
    async fn transcode_plan(
        &self,
        item: &PlexPlaybackItem,
        proxy_base: &str,
        local_playback: Option<&MediaPlaybackRecord>,
        poster: &str,
        web_url: String,
        server: &MediaServerRecord,
        client: &PlexClient,
        token: &str,
        burn_in_stream_id: Option<&str>,
        start_position_sec: Option<i64>,
        target: Option<&PartTarget<'_>>,
    ) -> AppResult<PlaybackPlan> {
        let target = target
            .cloned()
            .or_else(|| first_part_target(item))
            .ok_or_else(|| {
                AppError::plex_transcode_required(
                    format!(
                        "Plex did not return a playable media file for {}. Open it in Plex instead.",
                        item.title
                    ),
                    web_url.clone(),
                )
            })?;
        apply_part_subtitle(
            client,
            token,
            target.part,
            burn_in_stream_id,
            start_position_sec,
        )
        .await?;
        let duration_sec = transcode_duration_sec(item);
        let resume_position_sec =
            start_position_sec.or_else(|| choose_resume(local_playback, item, duration_sec));
        let session_id = crate::proxy::random_hex(16)?;
        let query = crate::plex::client::transcode_query(
            &item.rating_key,
            &session_id,
            resume_position_sec.unwrap_or(0),
            target.media_index,
            target.part_index,
            burn_in_stream_id,
        )?;
        if let Err(error) = client.transcode_start_check(token, &query).await {
            tracing::warn!(
                code = error.code.as_str(),
                "Plex transcode start failed; keeping the web fallback"
            );
            return Err(AppError::plex_transcode_failed(
                format!(
                    "Plex could not start a transcode for {}. Open it in Plex instead.",
                    item.title
                ),
                web_url,
            ));
        }
        let url = transcode_proxy_url(proxy_base, &query)?;
        let subtitles = subtitle_tracks(proxy_base, &target.part.streams);
        let variant = PlaybackVariant {
            id: "transcoded".to_string(),
            label: "Transcoded".to_string(),
            url: url.clone(),
            kind: PlaybackKind::Hls,
            decoder: PlaybackDecoder::Web,
            format: Some(PlaybackFormatHint {
                container: Some("hls".to_string()),
                video_codec: None,
                audio_codec: None,
                confidence: FormatConfidence::Known,
            }),
            native_session_id: None,
            height: None,
            bitrate: None,
        };
        let episode_label = if item.kind == "episode" {
            item.grandparent_title.as_ref().map(|show| {
                let code = match (item.season, item.episode) {
                    (Some(season), Some(episode)) => format!(" · S{season} E{episode}"),
                    _ => String::new(),
                };
                format!("{show}{code} · Plex transcode · {}", server.name)
            })
        } else {
            None
        };
        let license_label = match burn_in_stream_id {
            Some(_) => format!("{} · Plex transcode · Burn-in subtitles", server.name),
            None => format!("{} · Plex transcode", server.name),
        };

        Ok(PlaybackPlan {
            title_id: crate::domain::media_item_boundary_id("plex", &server.id, &item.rating_key),
            title: item.title.clone(),
            year: item.year.unwrap_or(0),
            url,
            kind: PlaybackKind::Hls,
            variants: vec![variant],
            default_variant_id: "transcoded".to_string(),
            duration_sec,
            poster: poster.to_string(),
            subtitles,
            headers: Vec::new(),
            license_label: episode_label.unwrap_or(license_label),
            license_url: String::new(),
            source_page: web_url,
            source_name: "Plex".to_string(),
            play_session_id: Some(session_id),
            media_source_id: None,
            item_id: Some(item.rating_key.clone()),
            server_id: Some(server.id.clone()),
            resume_position_sec,
        })
    }

    pub async fn stop_transcode(
        &self,
        server: &MediaServerRecord,
        token: &str,
        session_id: &str,
        version: &str,
    ) -> AppResult<()> {
        client_for(server, version)?
            .stop_transcode(token, session_id)
            .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn report_progress(
        &self,
        server: &MediaServerRecord,
        token: &str,
        event: crate::jellyfin::client::PlaybackReportEvent,
        rating_key: &str,
        position_sec: i64,
        duration_sec: i64,
        played: bool,
        paused: bool,
        version: &str,
    ) -> AppResult<()> {
        let client = client_for(server, version)?;
        let state = match event {
            crate::jellyfin::client::PlaybackReportEvent::Playing => "playing",
            crate::jellyfin::client::PlaybackReportEvent::Progress => {
                if paused {
                    "paused"
                } else {
                    "playing"
                }
            }
            crate::jellyfin::client::PlaybackReportEvent::Stopped => "stopped",
        };
        client
            .report_timeline(token, rating_key, state, position_sec, duration_sec)
            .await?;
        if played && event == crate::jellyfin::client::PlaybackReportEvent::Stopped {
            client.scrobble(token, rating_key).await?;
        }
        Ok(())
    }

    async fn sections(
        &self,
        server: &MediaServerRecord,
        token: &str,
        version: &str,
    ) -> AppResult<Vec<PlexSection>> {
        if let Ok(cache) = self.sections.lock() {
            if let Some(entry) = cache.get(&server.id) {
                if entry.inserted.elapsed() <= Duration::from_secs(LIBRARY_PAGE_TTL_SECS) {
                    return Ok(entry.sections.clone());
                }
            }
        }
        let sections = client_for(server, version)?.sections(token).await?;
        self.store_sections(&server.id, sections.clone());
        Ok(sections)
    }

    fn store_sections(&self, server_id: &str, sections: Vec<PlexSection>) {
        if let Ok(mut cache) = self.sections.lock() {
            cache.insert(
                server_id.to_string(),
                SectionEntry {
                    inserted: Instant::now(),
                    sections,
                },
            );
            if cache.len() > 16 {
                let now = Instant::now();
                cache.retain(|_, entry| {
                    now.duration_since(entry.inserted) <= Duration::from_secs(LIBRARY_PAGE_TTL_SECS)
                });
            }
        }
    }

    fn cached_page(&self, key: &str) -> Option<MediaItemPage> {
        let cache = self.pages.lock().ok()?;
        let entry = cache.get(key)?;
        if entry.inserted.elapsed() > Duration::from_secs(LIBRARY_PAGE_TTL_SECS) {
            return None;
        }
        let mut page = entry.page.clone();
        page.stale = false;
        Some(page)
    }

    fn store_page(&self, key: String, page: MediaItemPage) {
        if let Ok(mut cache) = self.pages.lock() {
            cache.insert(
                key,
                PageEntry {
                    inserted: Instant::now(),
                    page,
                },
            );
            if cache.len() > 64 {
                let now = Instant::now();
                cache.retain(|_, entry| {
                    now.duration_since(entry.inserted) <= Duration::from_secs(LIBRARY_PAGE_TTL_SECS)
                });
            }
        }
    }
}

fn client_for(server: &MediaServerRecord, version: &str) -> AppResult<PlexClient> {
    let base_url = Url::parse(&server.base_url)
        .map_err(|_| AppError::media_server_invalid("The stored Plex address is invalid."))?;
    PlexClient::new(base_url, version).map(|client| client.for_server(&server.id))
}

fn select_direct_part(item: &PlexPlaybackItem) -> Option<PartTarget<'_>> {
    for (media_index, media) in item.media.iter().enumerate() {
        for (part_index, part) in media.parts.iter().enumerate() {
            let container = normalized_container(if part.container.is_empty() {
                &media.container
            } else {
                &part.container
            });
            if !matches!(container.as_str(), "mp4" | "m4v" | "webm") {
                continue;
            }
            if !plex_media_path_allowed(part.key.trim_start_matches('/')) {
                continue;
            }
            let Some(video) = stream_codec(media, part, 1) else {
                continue;
            };
            if !matches!(
                normalized_codec(&video).as_str(),
                "h264" | "avc" | "avc1" | "vp9" | "vp09"
            ) {
                continue;
            }
            if let Some(audio) = stream_codec(media, part, 2) {
                if !matches!(normalized_codec(&audio).as_str(), "aac" | "opus") {
                    continue;
                }
            }
            return Some(PartTarget {
                media_index,
                part_index,
                media,
                part,
                container,
            });
        }
    }
    None
}

/// The first part the native surface may open. Container and path must be
/// servable by the loopback proxy, and a video stream must exist. Codecs are
/// not restricted here: mpv decides, and a failure falls back once.
fn select_native_part(item: &PlexPlaybackItem) -> Option<PartTarget<'_>> {
    for (media_index, media) in item.media.iter().enumerate() {
        for (part_index, part) in media.parts.iter().enumerate() {
            let container = normalized_container(if part.container.is_empty() {
                &media.container
            } else {
                &part.container
            });
            if !matches!(container.as_str(), "mkv" | "mp4" | "m4v" | "webm") {
                continue;
            }
            if !plex_media_path_allowed(part.key.trim_start_matches('/')) {
                continue;
            }
            if stream_codec(media, part, 1).is_none() {
                continue;
            }
            return Some(PartTarget {
                media_index,
                part_index,
                media,
                part,
                container,
            });
        }
    }
    None
}

fn kind_for_container(container: &str) -> PlaybackKind {
    match container {
        "webm" => PlaybackKind::Webm,
        "mkv" => PlaybackKind::Mkv,
        _ => PlaybackKind::Mp4,
    }
}

fn format_hint(selected: &PartTarget<'_>) -> PlaybackFormatHint {
    PlaybackFormatHint {
        container: Some(selected.container.clone()),
        video_codec: stream_codec(selected.media, selected.part, 1)
            .map(|codec| normalized_codec(&codec)),
        audio_codec: stream_codec(selected.media, selected.part, 2)
            .map(|codec| normalized_codec(&codec)),
        confidence: FormatConfidence::Known,
    }
}

fn first_part_target(item: &PlexPlaybackItem) -> Option<PartTarget<'_>> {
    let media = item.media.first()?;
    let part = media.parts.first()?;
    let container = normalized_container(if part.container.is_empty() {
        &media.container
    } else {
        &part.container
    });
    Some(PartTarget {
        media_index: 0,
        part_index: 0,
        media,
        part,
        container,
    })
}

fn normalized_container(value: &str) -> String {
    value.trim().trim_start_matches('.').to_ascii_lowercase()
}

fn normalized_codec(value: &str) -> String {
    value.trim().to_ascii_lowercase()
}

fn stream_codec(
    media: &PlexPlaybackMedia,
    part: &PlexPlaybackPart,
    stream_type: i64,
) -> Option<String> {
    part.streams
        .iter()
        .find(|stream| stream.stream_type == Some(stream_type))
        .and_then(|stream| stream.codec.clone())
        .or_else(|| match stream_type {
            1 => media.video_codec.clone(),
            2 => media.audio_codec.clone(),
            _ => None,
        })
        .filter(|value| !value.trim().is_empty())
}

async fn apply_part_subtitle(
    client: &PlexClient,
    token: &str,
    part: &PlexPlaybackPart,
    burn_in_stream_id: Option<&str>,
    start_position_sec: Option<i64>,
) -> AppResult<()> {
    if let Some(stream_id) = burn_in_stream_id {
        if part.id.is_empty() {
            return Err(AppError::media_playback_failed(
                "Plex did not return a usable part id for subtitle burn-in.",
            ));
        }
        return client
            .set_part_subtitle(token, &part.id, Some(stream_id))
            .await;
    }
    if start_position_sec.is_some() && !part.id.is_empty() {
        if let Err(error) = client.set_part_subtitle(token, &part.id, None).await {
            tracing::warn!(
                code = error.code.as_str(),
                "Plex subtitle selection was not cleared"
            );
        }
    }
    Ok(())
}

fn subtitle_tracks(proxy_base: &str, streams: &[PlexPlaybackStream]) -> Vec<PlaybackSubtitle> {
    let mut seen = HashSet::new();
    streams
        .iter()
        .filter(|stream| stream.stream_type == Some(3))
        .filter_map(|stream| {
            let codec = stream.codec.as_deref().map(normalized_codec);
            let image = codec
                .as_deref()
                .is_some_and(|codec| IMAGE_SUBTITLE_CODECS.contains(&codec));
            let language = stream
                .language_tag
                .as_deref()
                .or(stream.language_code.as_deref())
                .or(stream.language.as_deref())
                .map(str::trim)
                .map(str::to_ascii_lowercase)
                .filter(|value| safe_subtitle_language(value))
                .unwrap_or_else(|| "und".to_string());
            let label = stream
                .display_title
                .as_deref()
                .or(stream.title.as_deref())
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| language.to_ascii_uppercase());
            let label: String = label.chars().take(80).collect();
            let label = if stream.forced {
                format!("{label} (Forced)")
            } else {
                label
            };

            if image {
                // Only a numeric Plex stream id can drive burn-in. The track
                // has no URL because the server renders it into the video.
                let id = stream.id.as_deref()?.trim();
                if !safe_burn_in_stream_id(id) || !seen.insert(id.to_string()) {
                    return None;
                }
                return Some(PlaybackSubtitle {
                    id: format!("plex-{id}"),
                    language,
                    label,
                    url: String::new(),
                    burn_in: true,
                });
            }

            let key = stream.key.as_deref()?.trim_start_matches('/');
            if !plex_subtitle_path_allowed(key) {
                return None;
            }
            let id = stream
                .id
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| key.rsplit('/').next().unwrap_or_default().to_string());
            if id.is_empty() || !seen.insert(id.clone()) {
                return None;
            }
            Some(PlaybackSubtitle {
                id: format!("plex-{id}"),
                language,
                label,
                url: format!("{proxy_base}/{key}"),
                burn_in: false,
            })
        })
        .collect()
}

fn safe_subtitle_language(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 16
        && value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-')
}

fn duration_sec(
    item: &PlexPlaybackItem,
    media: &PlexPlaybackMedia,
    part: &PlexPlaybackPart,
) -> i64 {
    [part.duration_ms, media.duration_ms, item.duration_ms]
        .into_iter()
        .find(|value| *value > 0)
        .map(|millis| millis / 1000)
        .unwrap_or(0)
}

/// A transcoded stream spans the whole item, so the item duration wins over a
/// single part duration.
fn transcode_duration_sec(item: &PlexPlaybackItem) -> i64 {
    [
        item.duration_ms,
        item.media
            .first()
            .map(|media| media.duration_ms)
            .unwrap_or(0),
    ]
    .into_iter()
    .find(|value| *value > 0)
    .map(|millis| millis / 1000)
    .unwrap_or(0)
}

fn transcode_proxy_url(proxy_base: &str, query: &[(&str, String)]) -> AppResult<String> {
    let mut url = Url::parse(proxy_base).map_err(|_| {
        AppError::media_playback_proxy("The local stream proxy address is invalid.")
    })?;
    let prefix = url.path().trim_end_matches('/');
    url.set_path(&format!("{prefix}/video/:/transcode/universal/start.m3u8"));
    url.set_query(None);
    {
        let mut pairs = url.query_pairs_mut();
        for (name, value) in query {
            pairs.append_pair(name, value);
        }
    }
    Ok(url.to_string())
}

/// Prefer the newer of the local `media_playback` row and the Plex
/// `viewOffset`. A completed row starts at zero. A position above 95 percent is
/// treated as finished and never resumes.
pub fn choose_resume(
    local: Option<&MediaPlaybackRecord>,
    item: &PlexPlaybackItem,
    duration_sec: i64,
) -> Option<i64> {
    let local_at = local.map(|record| record.updated_at).unwrap_or(0);
    let plex_at = item.last_viewed_at.unwrap_or(0);
    let candidate = if local.is_some() && local_at >= plex_at {
        let record = local?;
        if record.played {
            return None;
        }
        Some(record.position_sec)
    } else {
        if item.view_count > 0 {
            return None;
        }
        Some(item.view_offset_ms / 1000)
    };
    candidate
        .filter(|position| *position > 4)
        .filter(|position| duration_sec <= 0 || (*position as f64) < (duration_sec as f64) * 0.95)
}

/// Replace the direct Plex image URLs with authenticated loopback proxy URLs
/// after the page is persisted. The proxy URL carries only its own path token,
/// never the Plex token.
pub fn rewrite_page_image_urls(page: &mut MediaItemPage, base: &Url, proxy_base: &str) {
    if let Some(parent) = page.parent.as_mut() {
        rewrite_item_image_urls(parent, base, proxy_base);
    }
    for item in &mut page.items {
        rewrite_item_image_urls(item, base, proxy_base);
    }
}

/// The single-item form of [`rewrite_page_image_urls`], for a cached item read
/// back outside a browse page.
pub fn rewrite_item_image_urls(item: &mut MediaItemDto, base: &Url, proxy_base: &str) {
    if let Some(url) = item.poster_url.as_deref() {
        item.poster_url = proxy_media_url(proxy_base, base, url);
    }
    if let Some(url) = item.backdrop_url.as_deref() {
        item.backdrop_url = proxy_media_url(proxy_base, base, url);
    }
}

fn proxy_media_url(proxy_base: &str, base: &Url, direct: &str) -> Option<String> {
    let url = Url::parse(direct).ok()?;
    if url.scheme() != base.scheme()
        || url.host_str() != base.host_str()
        || url.port_or_known_default() != base.port_or_known_default()
    {
        return None;
    }
    let prefix = base.path().trim_end_matches('/');
    let relative = if prefix.is_empty() {
        url.path().trim_start_matches('/')
    } else {
        url.path().strip_prefix(prefix)?.trim_start_matches('/')
    };
    if !plex_image_path_allowed(relative) {
        return None;
    }
    let mut output = format!("{proxy_base}/{relative}");
    if let Some(query) = url.query().filter(|value| !value.is_empty()) {
        output.push('?');
        output.push_str(query);
    }
    Some(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jellyfin::mock::{MockJellyfin, Reply};
    use crate::plex::client::PlexPlaybackStream;

    fn server(base_url: &str) -> MediaServerRecord {
        MediaServerRecord {
            id: "px_test".to_string(),
            kind: "plex".to_string(),
            name: "Living Room Plex".to_string(),
            base_url: base_url.to_string(),
            user_id: "machine-1".to_string(),
            user_name: None,
            server_version: Some("1.41.4".to_string()),
            movie_libraries: Some(1),
            show_libraries: Some(1),
            created_at: 100,
            last_seen_at: None,
        }
    }

    #[test]
    fn pending_pins_are_spent_once_by_their_owner_only() {
        let service = PlexService::new();
        service.register_pin("tenant-1", "12345");
        assert!(
            !service.consume_pin("tenant-2", "12345"),
            "another tenant cannot spend it"
        );
        assert!(
            service.consume_pin("tenant-1", "12345"),
            "the owner spends it"
        );
        assert!(
            !service.consume_pin("tenant-1", "12345"),
            "a spent pin cannot be reused"
        );
        assert!(
            !service.consume_pin("tenant-1", "99999"),
            "an unknown pin never spends"
        );
    }

    fn mock_server() -> MockJellyfin {
        MockJellyfin::start(|request| {
            if request.path == "/" {
                Reply::json(
                    200,
                    r#"{"MediaContainer":{"friendlyName":"Living Room Plex","version":"1.41.4","machineIdentifier":"machine-1"}}"#,
                )
            } else if request.path == "/library/sections" {
                Reply::json(
                    200,
                    r#"{"MediaContainer":{"size":2,"Directory":[
                        {"key":"1","type":"movie","title":"Films"},
                        {"key":"2","type":"show","title":"Shows"}
                    ]}}"#,
                )
            } else if request.path.starts_with("/library/sections/1/all?") {
                Reply::json(
                    200,
                    r#"{"MediaContainer":{"size":1,"totalSize":1,"Video":[{
                        "ratingKey":"1001","type":"movie","title":"A Film","year":2024,
                        "duration":7200000,"thumb":"/library/metadata/1001/thumb"
                    }]}}"#,
                )
            } else if request.path == "/library/metadata/2001" {
                Reply::json(
                    200,
                    r#"{"MediaContainer":{"Directory":[{
                        "ratingKey":"2001","type":"show","title":"A Show","year":2020,
                        "leafCount":3,"viewedLeafCount":1
                    }]}}"#,
                )
            } else if request.path == "/library/metadata/2001/allLeaves" {
                Reply::json(
                    200,
                    r#"{"MediaContainer":{"size":3,"Video":[
                        {"ratingKey":"2101","type":"episode","title":"One","parentIndex":1,
                         "index":1,"parentRatingKey":"2200","grandparentRatingKey":"2001",
                         "duration":2700000},
                        {"ratingKey":"2102","type":"episode","title":"Two","parentIndex":1,
                         "index":2,"parentRatingKey":"2200","grandparentRatingKey":"2001",
                         "duration":2700000},
                        {"ratingKey":"2103","type":"episode","title":"Three","parentIndex":2,
                         "index":1,"parentRatingKey":"2202","grandparentRatingKey":"2001",
                         "duration":2700000}
                    ]}}"#,
                )
            } else {
                Reply::status(404)
            }
        })
    }

    #[tokio::test]
    async fn test_connection_reports_name_version_and_library_counts() {
        let mock = mock_server();
        let service = PlexService::new();
        let row = server(mock.base_url().as_str().trim_end_matches('/'));
        let health = service
            .test_connection(&row, "plex-secret", "0.67.0")
            .await
            .expect("health");
        assert_eq!(health.server_name, "Living Room Plex");
        assert_eq!(health.version, "1.41.4");
        assert_eq!(health.movie_libraries, 1);
        assert_eq!(health.show_libraries, 1);
        for request in mock.requests() {
            assert!(!request.path.contains("plex-secret"));
        }
    }

    #[tokio::test]
    async fn browse_starts_with_sections_then_reads_a_movie_library() {
        let mock = mock_server();
        let service = PlexService::new();
        let row = server(mock.base_url().as_str().trim_end_matches('/'));

        let views = service
            .browse(&row, "tok", &MediaServerBrowseInput::default(), "0.67.0")
            .await
            .expect("views");
        assert_eq!(views.source, "Plex");
        assert_eq!(views.items.len(), 2);
        assert_eq!(views.items[0].kind, "view");
        assert_eq!(views.items[0].library_type.as_deref(), Some("movie"));
        assert_eq!(views.items[1].library_type.as_deref(), Some("show"));

        let input = MediaServerBrowseInput {
            server_id: "px_test".to_string(),
            parent_id: Some("1".to_string()),
            ..MediaServerBrowseInput::default()
        };
        let movies = service
            .browse(&row, "tok", &input, "0.67.0")
            .await
            .expect("movies");
        assert_eq!(
            movies.parent.as_ref().map(|item| item.title.as_str()),
            Some("Films")
        );
        assert_eq!(movies.items.len(), 1);
        assert_eq!(movies.items[0].kind, "movie");
        assert_eq!(movies.items[0].item_id, "1001");

        let before = mock.requests().len();
        let cached = service
            .browse(&row, "tok", &input, "0.67.0")
            .await
            .expect("cached");
        assert_eq!(cached.items.len(), 1);
        assert_eq!(mock.requests().len(), before);
    }

    #[tokio::test]
    async fn search_returns_a_flat_page_without_sections() {
        let mock = MockJellyfin::start(|request| {
            if request.path.starts_with("/hubs/search?") {
                Reply::json(
                    200,
                    r#"{"MediaContainer":{"size":1,"Hub":[
                        {"type":"movie","title":"Movies","size":2,"Metadata":[
                          {"ratingKey":"1","type":"movie","title":"Marquee Direct Play Test","year":2026},
                          {"ratingKey":"2","type":"movie","title":"Marquee Transcode Test","year":2026}
                        ]}
                    ]}}"#,
                )
            } else {
                Reply::status(404)
            }
        });
        let service = PlexService::new();
        let row = server(mock.base_url().as_str().trim_end_matches('/'));
        let page = service
            .browse(
                &row,
                "tok",
                &MediaServerBrowseInput {
                    server_id: "px_test".to_string(),
                    query: Some("Marquee".to_string()),
                    per_page: Some(10),
                    ..MediaServerBrowseInput::default()
                },
                "0.67.0",
            )
            .await
            .expect("search");
        assert_eq!(page.items.len(), 2);
        assert_eq!(page.total, 2);
        assert!(page.parent.is_none());
        assert_eq!(page.source, "Plex");
        let paths: Vec<String> = mock
            .requests()
            .into_iter()
            .map(|request| request.path)
            .collect();
        assert!(paths.iter().any(|path| path.starts_with("/hubs/search?")));
        assert!(!paths
            .iter()
            .any(|path| path.starts_with("/library/sections")));

        let second = service
            .browse(
                &row,
                "tok",
                &MediaServerBrowseInput {
                    server_id: "px_test".to_string(),
                    query: Some("Marquee".to_string()),
                    page: Some(2),
                    per_page: Some(1),
                    ..MediaServerBrowseInput::default()
                },
                "0.67.0",
            )
            .await
            .expect("search page two");
        assert_eq!(second.items.len(), 1);
        assert_eq!(second.items[0].item_id, "2");
        assert!(!second.has_next);
    }

    #[tokio::test]
    async fn show_detail_returns_all_episodes_across_pages() {
        let mock = mock_server();
        let service = PlexService::new();
        let row = server(mock.base_url().as_str().trim_end_matches('/'));
        let first = service
            .browse(
                &row,
                "tok",
                &MediaServerBrowseInput {
                    server_id: "px_test".to_string(),
                    parent_id: Some("2001".to_string()),
                    per_page: Some(2),
                    ..MediaServerBrowseInput::default()
                },
                "0.67.0",
            )
            .await
            .expect("show");
        assert_eq!(
            first.parent.as_ref().map(|item| item.kind.as_str()),
            Some("series")
        );
        assert_eq!(first.items.len(), 2);
        assert_eq!(first.total, 3);
        assert!(first.has_next);
        assert_eq!(first.items[0].season, Some(1));
        assert_eq!(first.items[1].episode, Some(2));

        let second = service
            .browse(
                &row,
                "tok",
                &MediaServerBrowseInput {
                    server_id: "px_test".to_string(),
                    parent_id: Some("2001".to_string()),
                    page: Some(2),
                    per_page: Some(2),
                    ..MediaServerBrowseInput::default()
                },
                "0.67.0",
            )
            .await
            .expect("page two");
        assert_eq!(second.items.len(), 1);
        assert_eq!(second.items[0].season, Some(2));
        assert!(!second.has_next);
    }

    #[tokio::test]
    async fn a_token_for_another_server_is_rejected() {
        let mock = mock_server();
        let service = PlexService::new();
        let mut row = server(mock.base_url().as_str().trim_end_matches('/'));
        row.user_id = "machine-other".to_string();
        let error = service
            .test_connection(&row, "tok", "0.67.0")
            .await
            .expect_err("wrong server");
        assert_eq!(error.code, crate::error::ErrorCode::MediaServerAuth);
    }

    #[test]
    fn proxy_urls_keep_the_token_out_and_reject_other_paths() {
        let base = Url::parse("http://192.168.50.20:32400").expect("base");
        let rewrite = |direct: &str| proxy_media_url("http://127.0.0.1:9/abc", &base, direct);
        assert_eq!(
            rewrite("http://192.168.50.20:32400/library/metadata/1001/thumb?width=300").as_deref(),
            Some("http://127.0.0.1:9/abc/library/metadata/1001/thumb?width=300")
        );
        assert!(rewrite("http://192.168.50.20:32400/library/sections/1/all").is_none());
        assert!(rewrite("http://192.168.50.20:32400/library/metadata/1001/children").is_none());
        assert!(rewrite("http://evil.example/library/metadata/1001/thumb").is_none());
    }

    fn playback_item(
        view_offset_ms: i64,
        view_count: i64,
        last_viewed_at: Option<i64>,
    ) -> PlexPlaybackItem {
        PlexPlaybackItem {
            rating_key: "1001".to_string(),
            kind: "movie".to_string(),
            title: "A Film".to_string(),
            grandparent_title: None,
            season: None,
            episode: None,
            year: Some(2024),
            duration_ms: 7_200_000,
            view_offset_ms,
            last_viewed_at,
            view_count,
            thumb: Some("/library/metadata/1001/thumb".to_string()),
            media: Vec::new(),
        }
    }

    fn local_playback(position_sec: i64, played: bool, updated_at: i64) -> MediaPlaybackRecord {
        MediaPlaybackRecord {
            server_id: "px_test".to_string(),
            item_id: "1001".to_string(),
            position_sec,
            duration_sec: 7200,
            played,
            play_session_id: None,
            updated_at,
        }
    }

    #[test]
    fn resume_uses_the_newer_position_and_completed_rows_start_at_zero() {
        let plex_partial = playback_item(300_000, 0, Some(100));
        assert_eq!(
            choose_resume(Some(&local_playback(120, false, 200)), &plex_partial, 7200),
            Some(120)
        );
        assert_eq!(
            choose_resume(Some(&local_playback(120, false, 50)), &plex_partial, 7200),
            Some(300)
        );
        assert_eq!(
            choose_resume(Some(&local_playback(120, true, 200)), &plex_partial, 7200),
            None
        );
        assert_eq!(
            choose_resume(Some(&local_playback(120, false, 50)), &plex_partial, 7200),
            Some(300)
        );
        let plex_completed = playback_item(0, 1, Some(300));
        assert_eq!(
            choose_resume(
                Some(&local_playback(120, false, 200)),
                &plex_completed,
                7200
            ),
            None
        );
        assert_eq!(choose_resume(None, &plex_partial, 7200), Some(300));
        let near_end = playback_item(7_000_000, 0, Some(100));
        assert_eq!(choose_resume(None, &near_end, 7200), None);
        let tiny = playback_item(2_000, 0, Some(100));
        assert_eq!(choose_resume(None, &tiny, 7200), None);
    }

    #[test]
    fn subtitle_tracks_keep_text_and_map_image_tracks_for_burn_in() {
        let streams = vec![
            PlexPlaybackStream {
                id: Some("7".to_string()),
                stream_type: Some(3),
                codec: Some("srt".to_string()),
                language_tag: Some("en".to_string()),
                display_title: Some("English".to_string()),
                key: Some("/library/streams/7".to_string()),
                forced: true,
                ..PlexPlaybackStream::default()
            },
            PlexPlaybackStream {
                id: Some("8".to_string()),
                stream_type: Some(3),
                codec: Some("pgs".to_string()),
                language_tag: Some("fr".to_string()),
                display_title: Some("French".to_string()),
                key: Some("/library/streams/8".to_string()),
                ..PlexPlaybackStream::default()
            },
            PlexPlaybackStream {
                id: Some("not-a-number".to_string()),
                stream_type: Some(3),
                codec: Some("vobsub".to_string()),
                key: Some("/library/streams/9".to_string()),
                ..PlexPlaybackStream::default()
            },
        ];
        let tracks = subtitle_tracks("http://127.0.0.1:9/abc", &streams);
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].id, "plex-7");
        assert_eq!(tracks[0].label, "English (Forced)");
        assert_eq!(tracks[0].url, "http://127.0.0.1:9/abc/library/streams/7");
        assert!(!tracks[0].burn_in);
        assert_eq!(tracks[1].id, "plex-8");
        assert_eq!(tracks[1].language, "fr");
        assert_eq!(tracks[1].label, "French");
        assert_eq!(tracks[1].url, "");
        assert!(tracks[1].burn_in);
    }

    #[test]
    fn direct_part_selection_skips_incompatible_media() {
        let mut item = playback_item(0, 0, None);
        item.media = vec![
            PlexPlaybackMedia {
                id: "11".to_string(),
                container: "mkv".to_string(),
                duration_ms: 7_200_000,
                bitrate: None,
                height: Some(2160),
                video_codec: Some("hevc".to_string()),
                audio_codec: Some("ac3".to_string()),
                parts: vec![PlexPlaybackPart {
                    id: "21".to_string(),
                    key: "/library/parts/21/1700000000/film.mkv".to_string(),
                    container: "mkv".to_string(),
                    duration_ms: 7_200_000,
                    streams: vec![
                        PlexPlaybackStream {
                            stream_type: Some(1),
                            codec: Some("hevc".to_string()),
                            height: Some(2160),
                            bitrate: None,
                            ..PlexPlaybackStream::default()
                        },
                        PlexPlaybackStream {
                            stream_type: Some(2),
                            codec: Some("ac3".to_string()),
                            height: None,
                            bitrate: None,
                            ..PlexPlaybackStream::default()
                        },
                    ],
                }],
            },
            PlexPlaybackMedia {
                id: "12".to_string(),
                container: "mp4".to_string(),
                duration_ms: 7_200_000,
                bitrate: Some(8_000_000),
                height: Some(1080),
                video_codec: Some("h264".to_string()),
                audio_codec: Some("aac".to_string()),
                parts: vec![PlexPlaybackPart {
                    id: "22".to_string(),
                    key: "/library/parts/22/1700000000/film.mp4".to_string(),
                    container: "mp4".to_string(),
                    duration_ms: 7_200_000,
                    streams: vec![
                        PlexPlaybackStream {
                            stream_type: Some(1),
                            codec: Some("h264".to_string()),
                            height: Some(1080),
                            bitrate: Some(8_000_000),
                            ..PlexPlaybackStream::default()
                        },
                        PlexPlaybackStream {
                            stream_type: Some(2),
                            codec: Some("aac".to_string()),
                            height: None,
                            bitrate: None,
                            ..PlexPlaybackStream::default()
                        },
                    ],
                }],
            },
        ];
        let selected = select_direct_part(&item).expect("direct part");
        assert_eq!(selected.media.id, "12");
        assert_eq!(selected.part.id, "22");
        assert_eq!(selected.container, "mp4");
        assert_eq!(selected.media_index, 1);
        assert_eq!(selected.part_index, 0);

        item.media.truncate(1);
        assert!(select_direct_part(&item).is_none());
    }

    #[test]
    fn direct_part_selection_accepts_webm_vp9_opus() {
        let mut item = playback_item(0, 0, None);
        item.media = vec![PlexPlaybackMedia {
            id: "31".to_string(),
            container: "webm".to_string(),
            duration_ms: 1_000_000,
            bitrate: Some(2_000_000),
            height: Some(720),
            video_codec: Some("vp9".to_string()),
            audio_codec: Some("opus".to_string()),
            parts: vec![PlexPlaybackPart {
                id: "41".to_string(),
                key: "/library/parts/41/film.webm".to_string(),
                container: "webm".to_string(),
                duration_ms: 1_000_000,
                streams: vec![],
            }],
        }];
        let selected = select_direct_part(&item).expect("webm");
        assert_eq!(selected.container, "webm");
    }

    #[test]
    fn native_part_selection_takes_mkv_when_the_webview_cannot() {
        let mut item = playback_item(0, 0, None);
        item.media = vec![PlexPlaybackMedia {
            id: "11".to_string(),
            container: "mkv".to_string(),
            duration_ms: 7_200_000,
            bitrate: Some(5_000_000),
            height: Some(1080),
            video_codec: Some("h264".to_string()),
            audio_codec: Some("ac3".to_string()),
            parts: vec![PlexPlaybackPart {
                id: "21".to_string(),
                key: "/library/parts/21/1700000000/film.mkv".to_string(),
                container: "mkv".to_string(),
                duration_ms: 7_200_000,
                streams: vec![
                    PlexPlaybackStream {
                        stream_type: Some(1),
                        codec: Some("h264".to_string()),
                        height: Some(1080),
                        bitrate: Some(5_000_000),
                        ..PlexPlaybackStream::default()
                    },
                    PlexPlaybackStream {
                        stream_type: Some(2),
                        codec: Some("ac3".to_string()),
                        ..PlexPlaybackStream::default()
                    },
                ],
            }],
        }];

        assert!(select_direct_part(&item).is_none());
        let selected = select_native_part(&item).expect("native part");
        assert_eq!(selected.container, "mkv");
        assert_eq!(selected.part.id, "21");
        assert_eq!(kind_for_container(&selected.container), PlaybackKind::Mkv);
        let hint = format_hint(&selected);
        assert_eq!(hint.container.as_deref(), Some("mkv"));
        assert_eq!(hint.video_codec.as_deref(), Some("h264"));
        assert_eq!(hint.audio_codec.as_deref(), Some("ac3"));
        assert_eq!(hint.confidence, FormatConfidence::Known);
    }

    #[test]
    fn native_part_selection_rejects_unservable_paths_and_missing_video() {
        let mut item = playback_item(0, 0, None);
        item.media = vec![PlexPlaybackMedia {
            id: "11".to_string(),
            container: "mkv".to_string(),
            duration_ms: 7_200_000,
            bitrate: None,
            height: None,
            video_codec: Some("h264".to_string()),
            audio_codec: None,
            parts: vec![PlexPlaybackPart {
                id: "21".to_string(),
                key: "/library/parts/21/1700000000/film.exe".to_string(),
                container: "mkv".to_string(),
                duration_ms: 7_200_000,
                streams: vec![PlexPlaybackStream {
                    stream_type: Some(1),
                    codec: Some("h264".to_string()),
                    ..PlexPlaybackStream::default()
                }],
            }],
        }];
        assert!(select_native_part(&item).is_none());

        item.media[0].parts[0].key = "/library/parts/21/1700000000/film.mkv".to_string();
        item.media[0].parts[0].streams.clear();
        item.media[0].video_codec = None;
        assert!(select_native_part(&item).is_none());
    }

    fn metadata_fixture() -> String {
        r#"{"MediaContainer":{"size":1,"Video":[{
            "ratingKey":"1001","type":"movie","title":"A Film","year":2024,
            "duration":7200000,"viewOffset":60000,"lastViewedAt":100,
            "viewCount":0,"thumb":"/library/metadata/1001/thumb",
            "librarySectionID":"1",
            "Media":[{
              "id":11,"container":"mkv","duration":7200000,"height":2160,
              "videoCodec":"hevc","audioCodec":"ac3",
              "Part":[{"id":21,"key":"/library/parts/21/1700000000/film.mkv",
                       "container":"mkv","duration":7200000,
                       "Stream":[
                         {"streamType":1,"codec":"hevc","height":2160},
                         {"streamType":2,"codec":"ac3"}
                       ]}]
            },{
              "id":12,"container":"mp4","duration":7200000,"bitrate":8000,
              "height":1080,"videoCodec":"h264","audioCodec":"aac",
              "Part":[{"id":22,"key":"/library/parts/22/1700000000/film.mp4",
                       "container":"mp4","duration":7200000,
                       "Stream":[
                         {"streamType":1,"codec":"h264","height":1080,"bitrate":8000},
                         {"streamType":2,"codec":"aac","language":"en"},
                         {"id":51,"streamType":3,"codec":"srt","language":"English",
                          "languageTag":"en","displayTitle":"English",
                          "key":"/library/streams/51"},
                          {"id":52,"streamType":3,"codec":"dvdsub",
                           "languageTag":"de","displayTitle":"German",
                           "key":"/library/streams/52"}
                       ]}]
            }]
        }]}}"#
            .to_string()
    }

    #[tokio::test]
    async fn playback_plan_selects_the_first_compatible_part_without_a_token() {
        let mock = MockJellyfin::start(|request| {
            if request.path == "/library/metadata/1001" {
                Reply::json(200, metadata_fixture())
            } else {
                Reply::status(404)
            }
        });
        let service = PlexService::new();
        let row = server(mock.base_url().as_str().trim_end_matches('/'));
        let plan = service
            .playback_plan(
                &row,
                "plex-secret-123",
                "1001",
                "http://127.0.0.1:9/abc",
                Some(&local_playback(120, false, 200)),
                "auto",
                "0.72.0",
                PlexPlaybackOptions::default(),
            )
            .await
            .expect("plan");
        assert_eq!(plan.title, "A Film");
        assert_eq!(plan.year, 2024);
        assert_eq!(plan.duration_sec, 7200);
        assert_eq!(plan.variants.len(), 1);
        assert_eq!(plan.variants[0].label, "Source");
        assert_eq!(plan.default_variant_id, "22");
        assert_eq!(
            plan.url,
            "http://127.0.0.1:9/abc/library/parts/22/1700000000/film.mp4"
        );
        assert_eq!(plan.resume_position_sec, Some(120));
        assert_eq!(plan.server_id.as_deref(), Some("px_test"));
        assert_eq!(plan.item_id.as_deref(), Some("1001"));
        assert_eq!(plan.subtitles.len(), 2);
        assert_eq!(plan.subtitles[0].id, "plex-51");
        assert_eq!(plan.subtitles[0].language, "en");
        assert_eq!(plan.subtitles[0].label, "English");
        assert_eq!(
            plan.subtitles[0].url,
            "http://127.0.0.1:9/abc/library/streams/51"
        );
        assert!(!plan.subtitles[0].burn_in);
        assert!(!plan.subtitles[0].url.contains("plex-secret-123"));
        assert_eq!(plan.subtitles[1].id, "plex-52");
        assert_eq!(plan.subtitles[1].language, "de");
        assert_eq!(plan.subtitles[1].label, "German");
        assert_eq!(plan.subtitles[1].url, "");
        assert!(plan.subtitles[1].burn_in);
        assert!(plan
            .poster
            .starts_with("http://127.0.0.1:9/abc/library/metadata/1001/thumb"));
        assert!(plan
            .source_page
            .contains("/web/index.html#!/server/machine-1/"));
        assert!(!plan.url.contains("plex-secret-123"));
        assert!(!plan.source_page.contains("token"));
        for request in mock.requests() {
            assert!(!request.path.contains("plex-secret-123"));
            assert!(!request.path.contains("transcode"));
        }
    }

    #[tokio::test]
    async fn burn_in_plan_uses_hls_and_the_selected_part_at_the_requested_position() {
        let mock = MockJellyfin::start(|request| {
            if request.path == "/library/metadata/1001" {
                Reply::json(200, metadata_fixture())
            } else if request.method == "PUT" && request.path.starts_with("/library/parts/22?") {
                Reply::status(200)
            } else if request
                .path
                .starts_with("/video/:/transcode/universal/decision?")
            {
                Reply::json(
                    200,
                    r#"{"MediaContainer":{"Metadata":[{"Media":[{"Part":[{"Stream":[
                        {"id":"52","streamType":3,"decision":"burn"}
                    ]}]}]}]}}"#,
                )
            } else if request
                .path
                .starts_with("/video/:/transcode/universal/start.m3u8?")
            {
                let session = query_value(&request.path, "session").expect("session");
                Reply::bytes(
                    200,
                    "application/vnd.apple.mpegurl",
                    format!(
                        "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=8000000\n/video/:/transcode/universal/session/{session}/base/index.m3u8\n"
                    )
                    .into_bytes(),
                )
            } else {
                Reply::status(404)
            }
        });
        let service = PlexService::new();
        let row = server(mock.base_url().as_str().trim_end_matches('/'));
        let plan = service
            .playback_plan(
                &row,
                "plex-secret-123",
                "1001",
                "http://127.0.0.1:9/abc",
                Some(&local_playback(120, false, 200)),
                "auto",
                "0.84.0",
                PlexPlaybackOptions {
                    burn_in_stream_id: Some("52"),
                    start_position_sec: Some(321),
                    force_transcode: false,
                },
            )
            .await
            .expect("burn-in plan");
        assert_eq!(plan.kind, PlaybackKind::Hls);
        assert_eq!(plan.resume_position_sec, Some(321));
        assert_eq!(plan.subtitles.len(), 2);
        assert!(plan.subtitles[1].burn_in);
        assert_eq!(plan.subtitles[1].url, "");
        assert!(plan.license_label.contains("Burn-in subtitles"));
        assert!(!plan.url.contains("plex-secret-123"));
        assert!(!plan.source_page.contains("token"));

        let url = Url::parse(&plan.url).expect("plan url");
        let params: HashMap<String, String> = url.query_pairs().into_owned().collect();
        assert_eq!(params.get("mediaIndex").map(String::as_str), Some("1"));
        assert_eq!(params.get("partIndex").map(String::as_str), Some("0"));
        assert_eq!(params.get("offset").map(String::as_str), Some("321"));
        assert_eq!(params.get("subtitles").map(String::as_str), Some("burn"));
        assert_eq!(
            params.get("subtitleStreamID").map(String::as_str),
            Some("52")
        );

        let requests = mock.requests();
        let start = requests
            .iter()
            .find(|request| {
                request
                    .path
                    .starts_with("/video/:/transcode/universal/start.m3u8?")
            })
            .expect("start request");
        assert_eq!(
            start.headers.get("x-plex-token").map(String::as_str),
            Some("plex-secret-123")
        );
        assert!(!start.path.contains("plex-secret-123"));
        assert!(start.path.contains("subtitles=burn"));
        assert!(start.path.contains("subtitleStreamID=52"));

        let selection = requests
            .iter()
            .find(|request| request.method == "PUT")
            .expect("part subtitle selection");
        assert!(selection.path.starts_with("/library/parts/22?"));
        assert!(selection.path.contains("subtitleStreamID=52"));
        assert!(selection.path.contains("allParts=1"));
        assert_eq!(
            selection.headers.get("x-plex-token").map(String::as_str),
            Some("plex-secret-123")
        );
        assert!(!selection.path.contains("plex-secret-123"));

        let decision = requests
            .iter()
            .find(|request| {
                request
                    .path
                    .starts_with("/video/:/transcode/universal/decision?")
            })
            .expect("decision request");
        assert_eq!(
            decision.headers.get("x-plex-token").map(String::as_str),
            Some("plex-secret-123")
        );
        assert!(!decision.path.contains("plex-secret-123"));
    }

    fn transcode_metadata_fixture() -> String {
        r#"{"MediaContainer":{"size":1,"Video":[{
            "ratingKey":"1001","type":"movie","title":"A Film","year":2024,
            "duration":7200000,"viewOffset":60000,"lastViewedAt":100,
            "viewCount":0,"thumb":"/library/metadata/1001/thumb",
            "librarySectionID":"1",
            "Media":[{
              "id":11,"container":"mkv","duration":7200000,"height":2160,
              "videoCodec":"hevc","audioCodec":"ac3",
              "Part":[{"id":21,"key":"/library/parts/21/1700000000/film.mkv",
                       "container":"mkv","duration":7200000,
                       "Stream":[
                         {"streamType":1,"codec":"hevc","height":2160},
                         {"streamType":2,"codec":"ac3"},
                         {"id":61,"streamType":3,"codec":"srt","language":"English",
                          "languageTag":"en","displayTitle":"English",
                          "key":"/library/streams/61"}
                       ]}]
            }]
        }]}}"#
            .to_string()
    }

    fn query_value(path: &str, name: &str) -> Option<String> {
        let query = path.split_once('?')?.1;
        url::form_urlencoded::parse(query.as_bytes())
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    }

    #[tokio::test]
    async fn forced_transcode_uses_hls_for_an_incompatible_file_without_a_token() {
        let mock = MockJellyfin::start(|request| {
            if request.path == "/library/metadata/1001" {
                Reply::json(200, transcode_metadata_fixture())
            } else if request
                .path
                .starts_with("/video/:/transcode/universal/decision?")
            {
                Reply::json(200, r#"{"MediaContainer":{}}"#)
            } else if request
                .path
                .starts_with("/video/:/transcode/universal/start.m3u8?")
            {
                let session = query_value(&request.path, "session").expect("session");
                Reply::bytes(
                    200,
                    "application/vnd.apple.mpegurl",
                    format!(
                        "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=8000000\n/video/:/transcode/universal/session/{session}/base/index.m3u8\n"
                    )
                    .into_bytes(),
                )
            } else {
                Reply::status(404)
            }
        });
        let service = PlexService::new();
        let row = server(mock.base_url().as_str().trim_end_matches('/'));
        let plan = service
            .playback_plan(
                &row,
                "plex-secret-123",
                "1001",
                "http://127.0.0.1:9/abc",
                None,
                "auto",
                "0.84.0",
                PlexPlaybackOptions {
                    force_transcode: true,
                    ..PlexPlaybackOptions::default()
                },
            )
            .await
            .expect("transcode plan");
        assert_eq!(plan.kind, PlaybackKind::Hls);
        assert_eq!(plan.title, "A Film");
        assert_eq!(plan.year, 2024);
        assert_eq!(plan.duration_sec, 7200);
        assert_eq!(plan.variants.len(), 1);
        assert_eq!(plan.variants[0].label, "Transcoded");
        assert_eq!(plan.default_variant_id, "transcoded");
        assert_eq!(plan.variants[0].kind, PlaybackKind::Hls);
        assert_eq!(plan.variants[0].url, plan.url);
        assert_eq!(plan.resume_position_sec, Some(60));
        assert_eq!(plan.subtitles.len(), 1);
        assert_eq!(plan.subtitles[0].id, "plex-61");
        assert_eq!(plan.subtitles[0].language, "en");
        assert_eq!(plan.subtitles[0].label, "English");
        assert!(!plan.subtitles[0].burn_in);
        assert_eq!(
            plan.subtitles[0].url,
            "http://127.0.0.1:9/abc/library/streams/61"
        );
        assert!(!plan.subtitles[0].url.contains("plex-secret-123"));
        let session = plan.play_session_id.clone().expect("session");
        assert_eq!(session.len(), 32);
        assert!(plan
            .poster
            .starts_with("http://127.0.0.1:9/abc/library/metadata/1001/thumb"));
        assert!(plan
            .source_page
            .contains("/web/index.html#!/server/machine-1/"));
        assert!(!plan.url.contains("plex-secret-123"));
        assert!(!plan.source_page.contains("token"));
        assert!(!plan.license_label.contains("plex-secret-123"));

        let url = Url::parse(&plan.url).expect("plan url");
        assert_eq!(url.path(), "/abc/video/:/transcode/universal/start.m3u8");
        let params: HashMap<String, String> = url.query_pairs().into_owned().collect();
        assert_eq!(
            params.get("path").map(String::as_str),
            Some("/library/metadata/1001")
        );
        assert_eq!(params.get("mediaIndex").map(String::as_str), Some("0"));
        assert_eq!(params.get("partIndex").map(String::as_str), Some("0"));
        assert_eq!(params.get("protocol").map(String::as_str), Some("hls"));
        assert_eq!(params.get("directPlay").map(String::as_str), Some("0"));
        assert_eq!(params.get("directStream").map(String::as_str), Some("1"));
        assert_eq!(params.get("fastSeek").map(String::as_str), Some("1"));
        assert_eq!(params.get("copyts").map(String::as_str), Some("1"));
        assert_eq!(
            params.get("session").map(String::as_str),
            Some(session.as_str())
        );
        assert_eq!(params.get("offset").map(String::as_str), Some("60"));

        let start = mock
            .requests()
            .into_iter()
            .find(|request| {
                request
                    .path
                    .starts_with("/video/:/transcode/universal/start.m3u8?")
            })
            .expect("start request");
        assert_eq!(
            start.headers.get("x-plex-token").map(String::as_str),
            Some("plex-secret-123")
        );
        assert_eq!(
            start
                .headers
                .get("x-plex-client-identifier")
                .map(String::as_str),
            Some(crate::plex::client::CLIENT_ID)
        );
        assert!(!start.path.contains("plex-secret-123"));
    }

    #[tokio::test]
    async fn playback_plan_prefers_the_native_surface_for_an_mkv_part() {
        let mock = MockJellyfin::start(|request| {
            if request.path == "/library/metadata/1001" {
                Reply::json(200, transcode_metadata_fixture())
            } else {
                Reply::status(500)
            }
        });
        let service = PlexService::new();
        let row = server(mock.base_url().as_str().trim_end_matches('/'));
        let plan = service
            .playback_plan(
                &row,
                "plex-secret-123",
                "1001",
                "http://127.0.0.1:9/abc",
                None,
                "auto",
                "0.84.0",
                PlexPlaybackOptions::default(),
            )
            .await
            .expect("native plan");
        assert_eq!(plan.kind, PlaybackKind::Mkv);
        assert_eq!(plan.variants.len(), 1);
        let variant = &plan.variants[0];
        assert_eq!(variant.decoder, PlaybackDecoder::Native);
        assert_eq!(variant.kind, PlaybackKind::Mkv);
        assert!(variant
            .url
            .starts_with("http://127.0.0.1:9/abc/library/parts/"));
        assert!(!variant.url.contains("plex-secret-123"));
        assert_eq!(
            variant
                .format
                .as_ref()
                .and_then(|format| format.container.as_deref()),
            Some("mkv")
        );
        // The opaque session id is attached by the command that owns the map.
        assert!(variant.native_session_id.is_none());
        assert_eq!(plan.license_label, "Living Room Plex · Native play");
        assert!(mock
            .requests()
            .iter()
            .all(|request| !request.path.contains("/video/:/transcode")));
    }

    #[tokio::test]
    async fn a_failed_transcode_start_keeps_the_token_free_web_link() {
        let mock = MockJellyfin::start(|request| {
            if request.path == "/library/metadata/1001" {
                Reply::json(200, transcode_metadata_fixture())
            } else {
                Reply::status(500)
            }
        });
        let service = PlexService::new();
        let row = server(mock.base_url().as_str().trim_end_matches('/'));
        let error = service
            .playback_plan(
                &row,
                "plex-secret-123",
                "1001",
                "http://127.0.0.1:9/abc",
                None,
                "auto",
                "0.84.0",
                PlexPlaybackOptions {
                    force_transcode: true,
                    ..PlexPlaybackOptions::default()
                },
            )
            .await
            .expect_err("failed transcode");
        assert_eq!(error.code, crate::error::ErrorCode::PlexTranscodeFailed);
        let external = error.external_url.expect("external url");
        assert!(external.contains("/web/index.html#!/server/machine-1/"));
        assert!(external.contains("key=%2Flibrary%2Fmetadata%2F1001"));
        assert!(!external.contains("plex-secret-123"));
        assert!(!error.message.contains("plex-secret-123"));
        for request in mock.requests() {
            assert!(!request.path.contains("plex-secret-123"));
        }
    }

    #[tokio::test]
    async fn progress_reports_timeline_and_scrobbles_only_a_completed_stop() {
        let mock = MockJellyfin::start(|_| Reply::json(200, "{}"));
        let service = PlexService::new();
        let row = server(mock.base_url().as_str().trim_end_matches('/'));

        service
            .report_progress(
                &row,
                "plex-secret-123",
                crate::jellyfin::client::PlaybackReportEvent::Playing,
                "1001",
                10,
                7200,
                false,
                false,
                "0.72.0",
            )
            .await
            .expect("playing");
        let playing = mock.requests().pop().expect("playing request");
        assert!(playing.path.contains("state=playing"));
        assert!(playing.path.contains("time=10000"));
        assert!(playing.path.contains("duration=7200000"));

        service
            .report_progress(
                &row,
                "plex-secret-123",
                crate::jellyfin::client::PlaybackReportEvent::Progress,
                "1001",
                120,
                7200,
                false,
                true,
                "0.72.0",
            )
            .await
            .expect("paused");
        let paused = mock.requests().pop().expect("paused request");
        assert!(paused.path.contains("state=paused"));
        assert!(paused.path.contains("time=120000"));

        service
            .report_progress(
                &row,
                "plex-secret-123",
                crate::jellyfin::client::PlaybackReportEvent::Stopped,
                "1001",
                600,
                7200,
                false,
                false,
                "0.72.0",
            )
            .await
            .expect("unfinished stop");
        let stopped = mock.requests().pop().expect("stopped request");
        assert!(stopped.path.contains("state=stopped"));
        assert!(!stopped.path.starts_with("/:/scrobble"));

        service
            .report_progress(
                &row,
                "plex-secret-123",
                crate::jellyfin::client::PlaybackReportEvent::Stopped,
                "1001",
                7200,
                7200,
                true,
                false,
                "0.72.0",
            )
            .await
            .expect("completed stop");
        let completed = mock.requests().pop().expect("completed request");
        assert!(completed.path.starts_with("/:/scrobble?"));
        assert!(completed.path.contains("key=1001"));
        assert!(completed
            .path
            .contains("identifier=com.plexapp.plugins.library"));
        assert_eq!(
            completed.headers.get("x-plex-token").map(String::as_str),
            Some("plex-secret-123")
        );
        assert_eq!(
            completed
                .headers
                .get("x-plex-client-identifier")
                .map(String::as_str),
            Some(crate::plex::client::CLIENT_ID)
        );
        for request in mock.requests() {
            assert!(!request.path.contains("plex-secret-123"));
        }
    }
}
