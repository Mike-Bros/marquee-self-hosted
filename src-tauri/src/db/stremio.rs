use rusqlite::{Connection, OptionalExtension};

use crate::db::now_secs;
use crate::domain::{
    completion_threshold, episode_boundary_id, is_complete, percent, ProgressSummary,
};
use crate::error::{AppError, AppResult};

pub const MAX_LOG_ROWS: i64 = 500;
const MAX_MESSAGE_BYTES: usize = 2000;

/// One installed Stremio addon. The id is the manifest id. Stream URLs are
/// never stored; they are fetched live and validated on every streams call.
#[derive(Debug, Clone)]
pub struct StremioAddonRecord {
    pub id: String,
    pub manifest_url: String,
    pub name: String,
    pub version: String,
    pub manifest_json: String,
    pub resources_json: String,
    pub types_json: String,
    pub prefixes_json: String,
    pub enabled: bool,
    pub installed_at: i64,
    pub updated_at: i64,
}

pub fn upsert_addon(conn: &Connection, addon: &StremioAddonRecord) -> AppResult<()> {
    upsert_addon_for_tenant(conn, crate::db::scoped::MAINTENANCE_TENANT_ID, addon)
}

/// Store one addon row for one tenant. The tenant binds in the same statement,
/// and the conflict target is the tenant-scoped primary key, so the same
/// addon id can live in two tenants without either row touching the other.
pub fn upsert_addon_for_tenant(
    conn: &Connection,
    tenant_id: i64,
    addon: &StremioAddonRecord,
) -> AppResult<()> {
    conn.execute(
        "INSERT INTO stremio_addons
           (tenant_id, id, manifest_url, name, version, manifest_json, resources_json,
            types_json, prefixes_json, enabled, installed_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
         ON CONFLICT(tenant_id, id) DO UPDATE SET
           manifest_url = excluded.manifest_url,
           name = excluded.name,
           version = excluded.version,
           manifest_json = excluded.manifest_json,
           resources_json = excluded.resources_json,
           types_json = excluded.types_json,
           prefixes_json = excluded.prefixes_json,
           updated_at = excluded.updated_at",
        rusqlite::params![
            tenant_id,
            addon.id,
            addon.manifest_url,
            addon.name,
            addon.version,
            addon.manifest_json,
            addon.resources_json,
            addon.types_json,
            addon.prefixes_json,
            i64::from(addon.enabled),
            addon.installed_at,
            addon.updated_at
        ],
    )?;
    Ok(())
}

pub fn list_addons(conn: &Connection) -> AppResult<Vec<StremioAddonRecord>> {
    list_addons_for_tenant(conn, crate::db::scoped::MAINTENANCE_TENANT_ID)
}

pub fn list_addons_for_tenant(
    conn: &Connection,
    tenant_id: i64,
) -> AppResult<Vec<StremioAddonRecord>> {
    let mut statement = conn.prepare(
        "SELECT id, manifest_url, name, version, manifest_json, resources_json,
                types_json, prefixes_json, enabled, installed_at, updated_at
         FROM stremio_addons
         WHERE tenant_id = ?1
         ORDER BY installed_at ASC, id ASC",
    )?;
    let rows = statement.query_map([tenant_id], map_row)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn get_addon(conn: &Connection, id: &str) -> AppResult<Option<StremioAddonRecord>> {
    get_addon_for_tenant(conn, crate::db::scoped::MAINTENANCE_TENANT_ID, id)
}

pub fn get_addon_for_tenant(
    conn: &Connection,
    tenant_id: i64,
    id: &str,
) -> AppResult<Option<StremioAddonRecord>> {
    let row = conn
        .query_row(
            "SELECT id, manifest_url, name, version, manifest_json, resources_json,
                    types_json, prefixes_json, enabled, installed_at, updated_at
             FROM stremio_addons WHERE tenant_id = ?1 AND id = ?2",
            rusqlite::params![tenant_id, id],
            map_row,
        )
        .optional()?;
    Ok(row)
}

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<StremioAddonRecord> {
    Ok(StremioAddonRecord {
        id: row.get(0)?,
        manifest_url: row.get(1)?,
        name: row.get(2)?,
        version: row.get(3)?,
        manifest_json: row.get(4)?,
        resources_json: row.get(5)?,
        types_json: row.get(6)?,
        prefixes_json: row.get(7)?,
        enabled: row.get::<_, i64>(8)? != 0,
        installed_at: row.get(9)?,
        updated_at: row.get(10)?,
    })
}

pub fn set_enabled(conn: &Connection, id: &str, enabled: bool) -> AppResult<()> {
    set_enabled_for_tenant(conn, crate::db::scoped::MAINTENANCE_TENANT_ID, id, enabled)
}

pub fn set_enabled_for_tenant(
    conn: &Connection,
    tenant_id: i64,
    id: &str,
    enabled: bool,
) -> AppResult<()> {
    let changed = conn.execute(
        "UPDATE stremio_addons SET enabled = ?2, updated_at = ?3
         WHERE tenant_id = ?1 AND id = ?4",
        rusqlite::params![tenant_id, i64::from(enabled), now_secs(), id],
    )?;
    if changed == 0 {
        return Err(AppError::not_found("That Stremio addon is not installed."));
    }
    Ok(())
}

pub fn remove_addon(conn: &Connection, id: &str) -> AppResult<()> {
    remove_addon_for_tenant(conn, crate::db::scoped::MAINTENANCE_TENANT_ID, id)
}

pub fn remove_addon_for_tenant(conn: &Connection, tenant_id: i64, id: &str) -> AppResult<()> {
    let changed = conn.execute(
        "DELETE FROM stremio_addons WHERE tenant_id = ?1 AND id = ?2",
        rusqlite::params![tenant_id, id],
    )?;
    if changed == 0 {
        return Err(AppError::not_found("That Stremio addon is not installed."));
    }
    Ok(())
}

/// Find the local title that owns one IMDb id. Stream video ids carry the IMDb
/// id, so the plan and the progress write resolve through this lookup.
pub fn title_id_for_imdb(conn: &Connection, imdb: &str) -> AppResult<Option<i64>> {
    conn.query_row(
        "SELECT title_id FROM external_ids
          WHERE source = 'imdb' AND external_id = ?1 LIMIT 1",
        [imdb],
        |row| row.get(0),
    )
    .optional()
    .map_err(Into::into)
}

/// Build the boundary id for one internal title. A TMDB primary id becomes
/// `tmdb:movie:123` or `tmdb:tv:123`. Titles without one fall back to
/// `title:<row>`.
pub fn boundary_id_for_title(conn: &Connection, title_id: i64) -> AppResult<String> {
    let tmdb: Option<(String, String)> = conn
        .query_row(
            "SELECT kind, external_id FROM external_ids
              WHERE title_id = ?1 AND source = 'tmdb' AND is_primary = 1 LIMIT 1",
            [title_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    if let Some((kind, id)) = tmdb {
        if let Ok(numeric) = id.parse::<i64>() {
            if numeric > 0 {
                return Ok(crate::domain::title_boundary_id(&kind, numeric));
            }
        }
    }
    Ok(format!("title:{title_id}"))
}

/// Title, year, runtime and kind for one plan. Runtime is minutes in the
/// catalogue and becomes seconds in the plan.
pub fn title_meta(conn: &Connection, title_id: i64) -> AppResult<(String, i64, i64, String)> {
    conn.query_row(
        "SELECT title, year, runtime_min, kind FROM titles WHERE id = ?1",
        [title_id],
        |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<i64>>(1)?.unwrap_or(0),
                row.get::<_, Option<i64>>(2)?.unwrap_or(0),
                row.get::<_, String>(3)?,
            ))
        },
    )
    .optional()?
    .ok_or_else(|| AppError::not_found("That title is not in the local catalogue yet."))
}

/// Find one episode row for a series video id. Returns the row id and the
/// stored runtime in seconds when present.
pub fn episode_row_for(
    conn: &Connection,
    title_id: i64,
    season: i64,
    episode: i64,
) -> AppResult<Option<(i64, i64)>> {
    conn.query_row(
        "SELECT id, runtime_min FROM episodes
          WHERE title_id = ?1 AND season_number = ?2 AND episode_number = ?3 LIMIT 1",
        rusqlite::params![title_id, season, episode],
        |row| {
            let id: i64 = row.get(0)?;
            let runtime: Option<i64> = row.get(1)?;
            Ok((id, runtime.unwrap_or(0) * 60))
        },
    )
    .optional()
    .map_err(Into::into)
}

/// Keep one provider row per addon. The slug is the addon id so offers can
/// join through the normal provider table. The kind is public and the priority
/// sits after the curated services.
pub fn upsert_addon_provider(
    conn: &Connection,
    addon_id: &str,
    addon_name: &str,
    now: i64,
) -> AppResult<i64> {
    let name = addon_name.trim();
    let name = if name.is_empty() { addon_id } else { name };
    conn.execute(
        "INSERT INTO providers
            (slug, name, tmdb_provider_id, kind, logo_path, homepage,
             deep_link_template, deep_link_kind, display_priority, updated_at)
          VALUES (?1, ?2, NULL, 'public', NULL, NULL, NULL, NULL, 200, ?3)
          ON CONFLICT(slug) DO UPDATE SET
            name = excluded.name,
            updated_at = excluded.updated_at",
        rusqlite::params![addon_id, name, now],
    )?;
    conn.query_row(
        "SELECT id FROM providers WHERE slug = ?1",
        [addon_id],
        |row| row.get(0),
    )
    .map_err(Into::into)
}

/// Keep one offer row per title, episode, region and addon. The fingerprint
/// carries the addon id so two addons never share a row.
pub fn upsert_addon_offer(
    conn: &Connection,
    title_id: i64,
    episode_id: i64,
    region: &str,
    provider_id: i64,
    addon_id: &str,
    now: i64,
) -> AppResult<()> {
    let region = region.trim().to_ascii_uppercase();
    let region = if region.len() == 2 {
        region
    } else {
        "US".to_string()
    };
    let fingerprint = format!("stremio:{title_id}:{episode_id}:{region}:{provider_id}:addon");
    conn.execute(
        "INSERT INTO offers
            (title_id, episode_id, region, provider_id, monetization, quality,
             price_cents, currency, deep_link, source, confidence, observed_at,
             expires_at, fingerprint)
          VALUES (?1, ?2, ?3, ?4, 'addon', NULL, -1, NULL, NULL, 'extension',
                  1.0, ?5, NULL, ?6)
          ON CONFLICT(fingerprint) DO UPDATE SET
            episode_id = excluded.episode_id,
            region = excluded.region,
            provider_id = excluded.provider_id,
            observed_at = excluded.observed_at",
        rusqlite::params![
            title_id,
            if episode_id > 0 {
                Some(episode_id)
            } else {
                None::<i64>
            },
            region,
            provider_id,
            now,
            fingerprint
        ],
    )?;
    let _ = addon_id;
    Ok(())
}

/// Save Stremio playback with origin player. The history row keeps the addon
/// id as source id. Films complete at 90 percent and episodes at 80 percent.
/// The newest write wins because the row is replaced on conflict.
pub fn stremio_progress_set(
    conn: &mut Connection,
    title_id: i64,
    episode_id: i64,
    position_sec: i64,
    duration_sec: i64,
    completed_override: Option<bool>,
    addon_id: &str,
) -> AppResult<ProgressSummary> {
    stremio_progress_set_for_tenant(
        conn,
        crate::db::scoped::MAINTENANCE_TENANT_ID,
        ProgressWrite {
            title_id,
            episode_id,
            position_sec,
            duration_sec,
            completed: completed_override,
            source_id: addon_id,
        },
    )
}

/// One player progress write. The tenant is supplied by the caller so the
/// copied desktop path and the web surface share one checked implementation.
pub struct ProgressWrite<'a> {
    pub title_id: i64,
    pub episode_id: i64,
    pub position_sec: i64,
    pub duration_sec: i64,
    pub completed: Option<bool>,
    pub source_id: &'a str,
}

/// The tenant-bound form of [`stremio_progress_set`]. Every playback, history
/// and library statement names the tenant, so one user's progress can never be
/// read or written through another tenant's rows.
pub fn stremio_progress_set_for_tenant(
    conn: &mut Connection,
    tenant_id: i64,
    write: ProgressWrite<'_>,
) -> AppResult<ProgressSummary> {
    let ProgressWrite {
        title_id,
        episode_id,
        position_sec,
        duration_sec,
        completed: completed_override,
        source_id: addon_id,
    } = write;
    if position_sec < 0 || duration_sec < 0 {
        return Err(AppError::validation("Progress values cannot be negative."));
    }
    let kind: String =
        conn.query_row("SELECT kind FROM titles WHERE id = ?1", [title_id], |row| {
            row.get(0)
        })?;
    if episode_id > 0 {
        let owner: Option<i64> = conn
            .query_row(
                "SELECT title_id FROM episodes WHERE id = ?1",
                [episode_id],
                |row| row.get(0),
            )
            .optional()?;
        if owner != Some(title_id) {
            return Err(AppError::validation(
                "That episode does not belong to this title.",
            ));
        }
    }
    let duration_sec = duration_sec.clamp(0, 100 * 60 * 60);
    let position_sec = if duration_sec > 0 {
        position_sec.clamp(0, duration_sec)
    } else {
        position_sec.clamp(0, 100 * 60 * 60)
    };
    let threshold = completion_threshold(&kind, (episode_id > 0).then_some(episode_id));
    let completed =
        completed_override.unwrap_or_else(|| is_complete(position_sec, duration_sec, threshold));
    let previous: Option<i64> = conn
        .query_row(
            "SELECT completed FROM playback_state
              WHERE tenant_id = ?1 AND title_id = ?2 AND episode_id = ?3",
            rusqlite::params![tenant_id, title_id, episode_id],
            |row| row.get(0),
        )
        .optional()?;
    let now = now_secs();
    let transaction = conn.transaction()?;
    transaction.execute(
        "INSERT INTO playback_state
            (tenant_id, title_id, episode_id, position_sec, duration_sec, completed, origin,
             updated_at)
          VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'player', ?7)
          ON CONFLICT(tenant_id, title_id, episode_id) DO UPDATE SET
            position_sec = excluded.position_sec,
            duration_sec = excluded.duration_sec,
            completed = excluded.completed,
            origin = excluded.origin,
            updated_at = excluded.updated_at",
        rusqlite::params![
            tenant_id,
            title_id,
            episode_id,
            position_sec,
            duration_sec,
            i64::from(completed),
            now
        ],
    )?;
    if completed && previous != Some(1) {
        transaction.execute(
            "INSERT INTO history
                (tenant_id, title_id, episode_id, watched_at, position_sec, duration_sec,
                 completed, origin, source_id, deleted_at)
              VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, 'player', ?7, NULL)",
            rusqlite::params![
                tenant_id,
                title_id,
                episode_id,
                now,
                position_sec,
                duration_sec,
                addon_id
            ],
        )?;
    } else if !completed && previous == Some(1) {
        transaction.execute(
            "UPDATE history SET deleted_at = ?4
              WHERE tenant_id = ?1 AND id = (
                SELECT id FROM history
                WHERE tenant_id = ?1 AND title_id = ?2 AND episode_id = ?3
                  AND deleted_at IS NULL
                ORDER BY watched_at DESC LIMIT 1
              )",
            rusqlite::params![tenant_id, title_id, episode_id, now],
        )?;
    }
    transaction.execute(
        "UPDATE library SET last_activity_at = ?3
         WHERE tenant_id = ?1 AND title_id = ?2",
        rusqlite::params![tenant_id, title_id, now],
    )?;
    transaction.commit()?;
    conn.query_row(
        "SELECT ps.episode_id, e.season_number, e.episode_number, ps.position_sec,
                ps.duration_sec, ps.updated_at
          FROM playback_state ps LEFT JOIN episodes e ON e.id = ps.episode_id
          WHERE ps.tenant_id = ?1 AND ps.title_id = ?2 AND ps.episode_id = ?3",
        rusqlite::params![tenant_id, title_id, episode_id],
        |row| {
            let stored: i64 = row.get(0)?;
            let position: i64 = row.get(3)?;
            let duration: i64 = row.get(4)?;
            Ok(ProgressSummary {
                episode_id: (stored > 0).then(|| episode_boundary_id(stored)),
                season: row.get(1)?,
                episode: row.get(2)?,
                position_sec: position,
                duration_sec: duration,
                percent: percent(position, duration),
                updated_at: row.get(5)?,
            })
        },
    )
    .map_err(Into::into)
}

/// The IMDb id stored for a local title, used to build the Stremio video id.
pub fn imdb_id_for_title(conn: &Connection, title_id: i64) -> AppResult<Option<String>> {
    conn.query_row(
        "SELECT external_id FROM external_ids
         WHERE title_id = ?1 AND source = 'imdb' LIMIT 1",
        [title_id],
        |row| row.get(0),
    )
    .optional()
    .map_err(Into::into)
}

/// The primary TMDB id stored for a local title. Used to build the meta
/// lookup id when no IMDb id is stored yet.
pub fn tmdb_id_for_title(conn: &Connection, title_id: i64) -> AppResult<Option<String>> {
    conn.query_row(
        "SELECT external_id FROM external_ids
         WHERE title_id = ?1 AND source = 'tmdb' AND is_primary = 1 LIMIT 1",
        [title_id],
        |row| row.get(0),
    )
    .optional()
    .map_err(Into::into)
}

/// Cache one IMDb id found through a meta addon. No new table is used.
/// The row uses source imdb with an empty kind to match TMDB imports.
pub fn cache_imdb_id(conn: &Connection, title_id: i64, imdb: &str) -> AppResult<()> {
    let trimmed = imdb.trim().to_string();
    if trimmed.is_empty() {
        return Ok(());
    }
    conn.execute(
        "INSERT INTO external_ids
           (title_id, source, external_id, kind, is_primary, confidence,
            season_offset, episode_offset, updated_at)
         VALUES (?1, 'imdb', ?2, '', 0, 1.0, 0, 0, ?3)
         ON CONFLICT(source, external_id, kind) DO UPDATE SET
           title_id = excluded.title_id,
           updated_at = excluded.updated_at",
        rusqlite::params![title_id, trimmed, crate::db::now_secs()],
    )?;
    Ok(())
}

/// The local title kind: movie, series or anime. Anime maps to the Stremio
/// series type.
pub fn title_kind(conn: &Connection, title_id: i64) -> AppResult<String> {
    conn.query_row("SELECT kind FROM titles WHERE id = ?1", [title_id], |row| {
        row.get(0)
    })
    .optional()?
    .ok_or_else(|| AppError::not_found("That title is not in the local catalogue yet."))
}

pub fn insert_log(conn: &Connection, addon_id: &str, level: &str, message: &str) -> AppResult<()> {
    insert_log_for_tenant(
        conn,
        crate::db::scoped::MAINTENANCE_TENANT_ID,
        addon_id,
        level,
        message,
    )
}

pub fn insert_log_for_tenant(
    conn: &Connection,
    tenant_id: i64,
    addon_id: &str,
    level: &str,
    message: &str,
) -> AppResult<()> {
    let level = match level {
        "warn" | "error" => level,
        _ => "info",
    };
    conn.execute(
        "INSERT INTO stremio_addon_logs (tenant_id, addon_id, level, message, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![
            tenant_id,
            addon_id,
            level,
            sanitize_message(message),
            now_secs()
        ],
    )?;
    conn.execute(
        "DELETE FROM stremio_addon_logs
         WHERE tenant_id = ?1 AND addon_id = ?2
           AND id NOT IN (
             SELECT id FROM stremio_addon_logs
             WHERE tenant_id = ?1 AND addon_id = ?2
             ORDER BY id DESC
             LIMIT ?3
           )",
        rusqlite::params![tenant_id, addon_id, MAX_LOG_ROWS],
    )?;
    Ok(())
}

fn sanitize_message(message: &str) -> String {
    let mut cleaned: String = message
        .chars()
        .map(|c| {
            if c.is_control() && c != '\n' && c != '\t' {
                ' '
            } else {
                c
            }
        })
        .collect();
    if cleaned.len() > MAX_MESSAGE_BYTES {
        let mut end = MAX_MESSAGE_BYTES;
        while end > 0 && !cleaned.is_char_boundary(end) {
            end -= 1;
        }
        cleaned.truncate(end);
    }
    cleaned
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    fn record(id: &str) -> StremioAddonRecord {
        StremioAddonRecord {
            id: id.to_string(),
            manifest_url: "https://addons.example.com/manifest.json".to_string(),
            name: "Example".to_string(),
            version: "1.0.0".to_string(),
            manifest_json: "{\"id\":\"x\"}".to_string(),
            resources_json: "[\"stream\"]".to_string(),
            types_json: "[\"movie\"]".to_string(),
            prefixes_json: "[\"tt\"]".to_string(),
            enabled: true,
            installed_at: 100,
            updated_at: 100,
        }
    }

    #[test]
    fn addon_round_trip_toggle_and_remove() {
        let db = Db::open_in_memory().expect("db opens");
        db.with_conn(|conn| upsert_addon(conn, &record("com.example.one")))
            .expect("insert");
        let rows = db
            .with_conn(|conn| list_addons(conn))
            .expect("list returns installed rows");
        assert_eq!(rows.len(), 1);
        assert!(rows[0].enabled);

        db.with_conn(|conn| set_enabled(conn, "com.example.one", false))
            .expect("toggle off");
        let row = db
            .with_conn(|conn| get_addon(conn, "com.example.one"))
            .expect("lookup")
            .expect("row present");
        assert!(!row.enabled);

        db.with_conn(|conn| remove_addon(conn, "com.example.one"))
            .expect("remove");
        let missing = db
            .with_conn(|conn| get_addon(conn, "com.example.one"))
            .expect("lookup");
        assert!(missing.is_none());
    }

    #[test]
    fn same_id_upsert_keeps_enabled_and_logs_cascade() {
        let db = Db::open_in_memory().expect("db opens");
        db.with_conn(|conn| upsert_addon(conn, &record("com.example.two")))
            .expect("insert");
        db.with_conn(|conn| set_enabled(conn, "com.example.two", false))
            .expect("toggle off");
        db.with_conn(|conn| insert_log(conn, "com.example.two", "info", "added"))
            .expect("log");
        let mut next = record("com.example.two");
        next.version = "1.1.0".to_string();
        db.with_conn(|conn| upsert_addon(conn, &next))
            .expect("upsert");
        let row = db
            .with_conn(|conn| get_addon(conn, "com.example.two"))
            .expect("lookup")
            .expect("row present");
        assert_eq!(row.version, "1.1.0");
        assert!(!row.enabled);

        db.with_conn(|conn| remove_addon(conn, "com.example.two"))
            .expect("remove");
        let logs: i64 = db
            .with_conn(|conn| {
                Ok(conn.query_row(
                    "SELECT COUNT(*) FROM stremio_addon_logs WHERE addon_id = 'com.example.two'",
                    [],
                    |row| row.get(0),
                )?)
            })
            .expect("count logs");
        assert_eq!(logs, 0);
    }

    #[test]
    fn stremio_progress_writes_player_origin_and_newest_wins() {
        let db = Db::open_in_memory().expect("db opens");
        let title_id = db
            .with_conn(|conn| {
                conn.execute(
                    "INSERT INTO titles
                        (kind, title, sort_title, year, runtime_min, status,
                         metadata_json, fetched_at, updated_at)
                      VALUES ('movie', 'Fight Club', 'fight club', 1999, 139,
                              'Released', '{}', 100, 100)",
                    [],
                )?;
                let id = conn.last_insert_rowid();
                conn.execute(
                    "INSERT INTO external_ids
                        (title_id, source, external_id, kind, is_primary,
                         confidence, season_offset, episode_offset, updated_at)
                      VALUES (?1, 'imdb', 'tt0137523', 'movie', 1, 1.0, 0, 0, 100)",
                    [id],
                )?;
                Ok(id)
            })
            .expect("seed film");
        db.with_conn(|conn| {
            let first =
                stremio_progress_set(conn, title_id, 0, 90, 100, None, "com.example.addon")?;
            assert_eq!(first.percent, 90);
            let origin: String = conn.query_row(
                "SELECT origin FROM playback_state WHERE title_id = ?1 AND episode_id = 0",
                [title_id],
                |row| row.get(0),
            )?;
            assert_eq!(origin, "player");
            let history: (String, String) = conn.query_row(
                "SELECT origin, source_id FROM history
                  WHERE title_id = ?1 AND deleted_at IS NULL ORDER BY watched_at DESC LIMIT 1",
                [title_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )?;
            assert_eq!(history.0, "player");
            assert_eq!(history.1, "com.example.addon");
            let second =
                stremio_progress_set(conn, title_id, 0, 10, 100, None, "com.example.addon")?;
            assert_eq!(second.percent, 10);
            assert_eq!(second.position_sec, 10);
            let history_count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM history WHERE title_id = ?1 AND deleted_at IS NULL",
                [title_id],
                |row| row.get(0),
            )?;
            assert_eq!(history_count, 0);
            Ok(())
        })
        .expect("progress merges newest wins");
    }

    #[test]
    fn stremio_episode_progress_uses_eighty_percent_rule() {
        let db = Db::open_in_memory().expect("db opens");
        let (title_id, episode_id) = db
            .with_conn(|conn| {
                conn.execute(
                    "INSERT INTO titles
                        (kind, title, sort_title, year, runtime_min, status,
                         metadata_json, fetched_at, updated_at)
                      VALUES ('series', 'Test Show', 'test show', 2024, 45,
                              'Returning series', '{}', 100, 100)",
                    [],
                )?;
                let title_id = conn.last_insert_rowid();
                conn.execute(
                    "INSERT INTO external_ids
                        (title_id, source, external_id, kind, is_primary,
                         confidence, season_offset, episode_offset, updated_at)
                      VALUES (?1, 'imdb', 'tt0944947', 'series', 1, 1.0, 0, 0, 100)",
                    [title_id],
                )?;
                conn.execute(
                    "INSERT INTO episodes
                        (title_id, season_number, episode_number, name, updated_at)
                      VALUES (?1, 1, 1, 'One', 100)",
                    [title_id],
                )?;
                let episode_id = conn.last_insert_rowid();
                Ok((title_id, episode_id))
            })
            .expect("seed series");
        db.with_conn(|conn| {
            let progress = stremio_progress_set(
                conn,
                title_id,
                episode_id,
                80,
                100,
                None,
                "com.example.series",
            )?;
            assert_eq!(progress.percent, 80);
            let completed: i64 = conn.query_row(
                "SELECT completed FROM playback_state WHERE title_id = ?1 AND episode_id = ?2",
                rusqlite::params![title_id, episode_id],
                |row| row.get(0),
            )?;
            assert_eq!(completed, 1);
            let not_done = stremio_progress_set(
                conn,
                title_id,
                episode_id,
                79,
                100,
                None,
                "com.example.series",
            )?;
            assert_eq!(not_done.percent, 79);
            Ok(())
        })
        .expect("episode threshold");
    }

    #[test]
    fn stremio_offers_keep_unique_fingerprints_per_addon() {
        let db = Db::open_in_memory().expect("db opens");
        let title_id = db
            .with_conn(|conn| {
                conn.execute(
                    "INSERT INTO titles
                        (kind, title, sort_title, year, runtime_min, status,
                         metadata_json, fetched_at, updated_at)
                      VALUES ('movie', 'Fight Club', 'fight club', 1999, 139,
                              'Released', '{}', 100, 100)",
                    [],
                )?;
                Ok(conn.last_insert_rowid())
            })
            .expect("seed title");
        db.with_conn(|conn| {
            let first = upsert_addon_provider(conn, "com.example.one", "One", 100)?;
            let second = upsert_addon_provider(conn, "com.example.two", "Two", 100)?;
            assert_ne!(first, second);
            upsert_addon_offer(conn, title_id, 0, "US", first, "com.example.one", 100)?;
            upsert_addon_offer(conn, title_id, 0, "US", second, "com.example.two", 100)?;
            upsert_addon_offer(conn, title_id, 0, "US", first, "com.example.one", 200)?;
            let count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM offers WHERE source = 'extension' AND monetization = 'addon'",
                [],
                |row| row.get(0),
            )?;
            assert_eq!(count, 2);
            Ok(())
        })
        .expect("offers stay unique");
    }

    #[test]
    fn meta_fallback_fills_imdb() {
        let db = Db::open_in_memory().expect("db opens");
        let title_id = db
            .with_conn(|conn| {
                conn.execute(
                    "INSERT INTO titles
                        (kind, title, sort_title, year, runtime_min, status,
                         metadata_json, fetched_at, updated_at)
                      VALUES ('movie', 'Iron Man', 'iron man', 2008, 126,
                              'Released', '{}', 100, 100)",
                    [],
                )?;
                let id = conn.last_insert_rowid();
                conn.execute(
                    "INSERT INTO external_ids
                        (title_id, source, external_id, kind, is_primary,
                         confidence, season_offset, episode_offset, updated_at)
                      VALUES (?1, 'tmdb', '1726', 'movie', 1, 1.0, 0, 0, 100)",
                    [id],
                )?;
                Ok(id)
            })
            .expect("seed title");
        db.with_conn(|conn| {
            assert!(imdb_id_for_title(conn, title_id)?.is_none());
            assert_eq!(tmdb_id_for_title(conn, title_id)?.as_deref(), Some("1726"));
            cache_imdb_id(conn, title_id, "tt0371746")?;
            assert_eq!(
                imdb_id_for_title(conn, title_id)?.as_deref(),
                Some("tt0371746")
            );
            Ok(())
        })
        .expect("meta fallback fills imdb");
    }

    #[test]
    fn scoped_addons_stay_per_tenant_for_the_same_id() {
        let db = Db::open_in_memory().expect("db opens");
        db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO tenants (id, name, created_at, updated_at) VALUES (2, 'Second', 0, 0)",
                [],
            )?;
            // The same addon id and the same manifest address live in two
            // tenants at once, each with its own enabled flag and logs.
            upsert_addon_for_tenant(conn, 1, &record("com.example.shared"))?;
            let mut second = record("com.example.shared");
            second.name = "Second Tenant Addon".to_string();
            upsert_addon_for_tenant(conn, 2, &second)?;
            set_enabled_for_tenant(conn, 2, "com.example.shared", false)?;
            insert_log_for_tenant(conn, 1, "com.example.shared", "info", "tenant one log")?;
            insert_log_for_tenant(conn, 2, "com.example.shared", "warn", "tenant two log")?;

            let one = list_addons_for_tenant(conn, 1)?;
            let two = list_addons_for_tenant(conn, 2)?;
            assert_eq!(one.len(), 1);
            assert_eq!(two.len(), 1);
            assert!(
                one[0].enabled,
                "tenant two toggle must not touch tenant one"
            );
            assert!(!two[0].enabled);
            assert_eq!(two[0].name, "Second Tenant Addon");

            // A tenant with no such row answers as absent, never as found.
            assert!(get_addon_for_tenant(conn, 3, "com.example.shared")?.is_none());
            assert!(set_enabled_for_tenant(conn, 3, "com.example.shared", true).is_err());

            // Removing one tenant's row cascades only its own logs.
            remove_addon_for_tenant(conn, 1, "com.example.shared")?;
            let remaining_logs: i64 = conn.query_row(
                "SELECT COUNT(*) FROM stremio_addon_logs WHERE tenant_id = 2",
                [],
                |row| row.get(0),
            )?;
            assert_eq!(remaining_logs, 1);
            Ok(())
        })
        .expect("scoped tenant rows stay apart");
    }
}
