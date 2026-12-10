use std::collections::{HashMap, HashSet};

use rusqlite::types::Value;
use rusqlite::{params_from_iter, Connection, OptionalExtension};

use crate::db::catalog::{
    escape_like, load_library_entry, load_progress_map, load_summaries, resolve_title_id,
};
use crate::db::now_secs;
use crate::db::settings::AppSettings;
use crate::domain::{
    completion_threshold, episode_boundary_id, is_complete, percent, valid_library_status,
    ContinueEntryDto, ContinueListInput, EpisodeRefDto, HistoryClearResult, HistoryEntryDto,
    HistoryListInput, LibraryEntryDto, LibraryListInput, LibraryUpsertInput, NextUpDto,
    ProgressSetInput, ProgressSummary, TitleSummary,
};
use crate::error::{AppError, AppResult};

pub fn library_upsert(
    conn: &Connection,
    settings: &AppSettings,
    input: LibraryUpsertInput,
) -> AppResult<LibraryEntryDto> {
    if !valid_library_status(&input.status) {
        return Err(AppError::validation("Unknown library status."));
    }
    if let Some(rating) = input.rating {
        if !(0.0..=10.0).contains(&rating) {
            return Err(AppError::validation("A rating must be between 0 and 10."));
        }
    }
    if input
        .notes
        .as_ref()
        .is_some_and(|notes| notes.len() > 10_000)
    {
        return Err(AppError::validation(
            "Notes are limited to 10,000 characters.",
        ));
    }

    let title_id = resolve_title_id(conn, &input.title_id)?;
    let now = now_secs();
    conn.execute(
        "INSERT INTO library
           (title_id, status, rating, favorite, notes, added_at, updated_at, last_activity_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?6)
         ON CONFLICT(tenant_id, title_id) DO UPDATE SET
           status = excluded.status,
           rating = excluded.rating,
           favorite = excluded.favorite,
           notes = excluded.notes,
           updated_at = excluded.updated_at,
           last_activity_at = excluded.last_activity_at",
        rusqlite::params![
            title_id,
            input.status,
            input.rating,
            i64::from(input.favorite.unwrap_or(false)),
            input.notes,
            now,
            now
        ],
    )?;

    let mut entry = load_library_entry(conn, title_id)?
        .ok_or_else(|| AppError::not_found("The library entry was not found."))?;
    let summary = load_summaries(conn, &[title_id], &settings.region)?
        .into_iter()
        .next()
        .ok_or_else(|| AppError::not_found("The title was not found."))?;
    entry.title_id = summary.id.clone();
    entry.title = Some(summary);
    entry.progress = load_progress_map(conn, &[title_id])?.remove(&title_id);
    Ok(entry)
}

pub fn library_remove(conn: &Connection, boundary_id: &str) -> AppResult<()> {
    let title_id = resolve_title_id(conn, boundary_id)?;
    conn.execute("DELETE FROM library WHERE title_id = ?1", [title_id])?;
    Ok(())
}

pub fn library_list(
    conn: &Connection,
    settings: &AppSettings,
    input: LibraryListInput,
) -> AppResult<Vec<LibraryEntryDto>> {
    let limit = input.limit.unwrap_or(100).clamp(1, 200) as i64;
    let mut sql = String::from(
        "SELECT l.title_id FROM library l JOIN titles t ON t.id = l.title_id WHERE 1 = 1",
    );
    let mut values: Vec<Value> = Vec::new();

    if let Some(status) = input.status.filter(|status| !status.trim().is_empty()) {
        if !valid_library_status(&status) {
            return Err(AppError::validation("Unknown library status."));
        }
        sql.push_str(" AND l.status = ?");
        values.push(Value::Text(status));
    }

    if let Some(query) = input.query.filter(|query| !query.trim().is_empty()) {
        let pattern = format!("%{}%", escape_like(&query.trim().to_lowercase()));
        sql.push_str(" AND (t.sort_title LIKE ? ESCAPE '\\' OR lower(t.title) LIKE ? ESCAPE '\\')");
        values.push(Value::Text(pattern.clone()));
        values.push(Value::Text(pattern));
    }

    sql.push_str(" ORDER BY l.updated_at DESC, l.title_id ASC LIMIT ?");
    values.push(Value::Integer(limit));

    let mut statement = conn.prepare(&sql)?;
    let ids = statement
        .query_map(params_from_iter(values.iter()), |row| row.get(0))?
        .collect::<Result<Vec<i64>, _>>()?;

    let summaries = load_summaries(conn, &ids, &settings.region)?;
    let summary_map: HashMap<i64, TitleSummary> = ids.iter().copied().zip(summaries).collect();
    let progress = load_progress_map(conn, &ids)?;

    let mut entries = Vec::new();
    for title_id in ids {
        let Some(mut entry) = load_library_entry(conn, title_id)? else {
            continue;
        };
        let Some(summary) = summary_map.get(&title_id) else {
            continue;
        };
        entry.title_id = summary.id.clone();
        entry.title = Some(summary.clone());
        entry.progress = progress.get(&title_id).cloned();
        entries.push(entry);
    }

    Ok(entries)
}

/// Extension ids are opaque package ids. The extensions table holds the name
/// a card can show, so resolve it here rather than over IPC.
fn extension_source_labels(conn: &Connection) -> AppResult<HashMap<String, String>> {
    let mut statement = conn.prepare("SELECT id, name FROM extensions")?;
    let rows = statement.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut labels = HashMap::new();
    for row in rows {
        let (id, name) = row?;
        labels.insert(id, name);
    }
    Ok(labels)
}

fn extension_source_label(
    labels: &HashMap<String, String>,
    source: Option<&str>,
) -> Option<String> {
    source.and_then(|source| labels.get(source).cloned())
}

pub fn continue_list(
    conn: &Connection,
    settings: &AppSettings,
    input: ContinueListInput,
) -> AppResult<Vec<ContinueEntryDto>> {
    let include_completed = input.include_completed.unwrap_or(false);
    let limit = input.limit.unwrap_or(20).clamp(1, 20) as usize;
    let labels = extension_source_labels(conn)?;

    let mut statement = conn.prepare(
        "SELECT ps.title_id, t.kind, l.status, ps.episode_id, ps.position_sec, ps.duration_sec,
                ps.completed, ps.origin, ps.updated_at, e.season_number, e.episode_number,
                (SELECT h.source_id FROM history h
                  WHERE h.title_id = ps.title_id AND h.episode_id = ps.episode_id
                    AND h.deleted_at IS NULL
                  ORDER BY h.watched_at DESC LIMIT 1) AS source_id
         FROM (
           SELECT title_id, episode_id, position_sec, duration_sec, completed, origin, updated_at,
                  ROW_NUMBER() OVER (
                    PARTITION BY title_id ORDER BY updated_at DESC, episode_id DESC
                  ) AS rn
           FROM playback_state
         ) ps
         LEFT JOIN library l ON l.title_id = ps.title_id
         JOIN titles t ON t.id = ps.title_id
         LEFT JOIN episodes e ON e.id = ps.episode_id
         WHERE ps.rn = 1
         ORDER BY ps.updated_at DESC, ps.title_id ASC",
    )?;

    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, i64>(5)?,
                row.get::<_, i64>(6)? == 1,
                row.get::<_, String>(7)?,
                row.get::<_, i64>(8)?,
                row.get::<_, Option<i64>>(9)?,
                row.get::<_, Option<i64>>(10)?,
                row.get::<_, Option<String>>(11)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let title_ids = rows.iter().map(|row| row.0).collect::<Vec<_>>();
    let summaries = load_summaries(conn, &title_ids, &settings.region)?;
    let summary_map: HashMap<i64, TitleSummary> =
        title_ids.iter().copied().zip(summaries).collect();

    let mut entries = Vec::new();
    for (
        title_id,
        kind,
        status,
        episode_id,
        position_sec,
        duration_sec,
        completed,
        origin,
        updated_at,
        season,
        number,
        source_id,
    ) in rows
    {
        if entries.len() >= limit {
            break;
        }
        if !include_completed && status.as_deref() == Some("completed") {
            continue;
        }
        let Some(title) = summary_map.get(&title_id).cloned() else {
            continue;
        };
        let is_series = kind == "series" || kind == "anime";
        let next_episode = if is_series {
            next_episode_for(conn, title_id, episode_id, completed)?
        } else {
            None
        };
        if !include_completed && completed && next_episode.is_none() {
            continue;
        }
        if position_sec <= 0 && next_episode.is_none() {
            continue;
        }

        let total_episodes = title
            .episode_count
            .unwrap_or(0)
            .max(count_episodes(conn, title_id)?);
        let source_label = extension_source_label(&labels, source_id.as_deref());
        entries.push(ContinueEntryDto {
            title,
            progress: Some(ProgressSummary {
                episode_id: (episode_id > 0).then(|| episode_boundary_id(episode_id)),
                season,
                episode: number,
                position_sec,
                duration_sec,
                percent: percent(position_sec, duration_sec),
                updated_at,
            }),
            next_episode,
            total_episodes,
            last_source: origin,
            source_label,
            updated_at,
        });
    }

    Ok(entries)
}

fn count_episodes(conn: &Connection, title_id: i64) -> AppResult<i64> {
    conn.query_row(
        "SELECT COUNT(*) FROM episodes WHERE title_id = ?1",
        [title_id],
        |row| row.get(0),
    )
    .map_err(Into::into)
}

fn next_episode_for(
    conn: &Connection,
    title_id: i64,
    episode_id: i64,
    completed: bool,
) -> AppResult<Option<NextUpDto>> {
    if episode_id <= 0 {
        return first_episode(conn, title_id);
    }
    if !completed {
        return episode_at(conn, title_id, episode_id);
    }

    let after: Option<(i64, i64)> = conn
        .query_row(
            "SELECT season_number, episode_number FROM episodes WHERE id = ?1",
            [episode_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((season, number)) = after else {
        return first_episode(conn, title_id);
    };

    conn.query_row(
        "SELECT id, season_number, episode_number, name, still_path, air_date
         FROM episodes
         WHERE title_id = ?1 AND special = 0
           AND (season_number > ?2 OR (season_number = ?2 AND episode_number > ?3))
         ORDER BY season_number ASC, episode_number ASC LIMIT 1",
        rusqlite::params![title_id, season, number],
        |row| Ok(next_up_from_row(row)),
    )
    .optional()
    .map_err(Into::into)
}

fn episode_at(conn: &Connection, title_id: i64, episode_id: i64) -> AppResult<Option<NextUpDto>> {
    conn.query_row(
        "SELECT id, season_number, episode_number, name, still_path, air_date
         FROM episodes WHERE title_id = ?1 AND id = ?2",
        rusqlite::params![title_id, episode_id],
        |row| Ok(next_up_from_row(row)),
    )
    .optional()
    .map_err(Into::into)
}

fn first_episode(conn: &Connection, title_id: i64) -> AppResult<Option<NextUpDto>> {
    conn.query_row(
        "SELECT id, season_number, episode_number, name, still_path, air_date
         FROM episodes WHERE title_id = ?1 AND special = 0
         ORDER BY season_number ASC, episode_number ASC LIMIT 1",
        [title_id],
        |row| Ok(next_up_from_row(row)),
    )
    .optional()
    .map_err(Into::into)
}

fn next_up_from_row(row: &rusqlite::Row<'_>) -> NextUpDto {
    let id: i64 = row.get(0).unwrap_or(0);
    NextUpDto {
        episode_id: episode_boundary_id(id),
        season: row.get(1).unwrap_or(0),
        episode: row.get(2).unwrap_or(0),
        name: row
            .get::<_, Option<String>>(3)
            .unwrap_or_default()
            .unwrap_or_default(),
        still_path: row.get(4).unwrap_or_default(),
        air_date: row.get(5).unwrap_or_default(),
    }
}

pub fn progress_set(
    conn: &mut Connection,
    _settings: &AppSettings,
    input: ProgressSetInput,
) -> AppResult<ProgressSummary> {
    if input.position_sec < 0 || input.duration_sec < 0 {
        return Err(AppError::validation("Progress values cannot be negative."));
    }

    let title_id = resolve_title_id(conn, &input.title_id)?;
    let episode_id = match input.episode_id.as_deref() {
        None | Some("") | Some("0") => 0,
        Some(value) => crate::domain::parse_episode_boundary_id(value)
            .ok_or_else(|| AppError::validation("That episode id is invalid."))?,
    };

    let kind: String =
        conn.query_row("SELECT kind FROM titles WHERE id = ?1", [title_id], |row| {
            row.get(0)
        })?;

    if episode_id > 0 {
        let episode_title: Option<i64> = conn
            .query_row(
                "SELECT title_id FROM episodes WHERE id = ?1",
                [episode_id],
                |row| row.get(0),
            )
            .optional()?;
        if episode_title != Some(title_id) {
            return Err(AppError::validation(
                "That episode does not belong to this title.",
            ));
        }
    }

    let duration_sec = input.duration_sec;
    let position_sec = if duration_sec > 0 {
        input.position_sec.min(duration_sec)
    } else {
        input.position_sec
    };
    let threshold = completion_threshold(&kind, (episode_id > 0).then_some(episode_id));
    let completed = input
        .completed
        .unwrap_or_else(|| is_complete(position_sec, duration_sec, threshold));

    let previous_completed: Option<i64> = conn
        .query_row(
            "SELECT completed FROM playback_state WHERE title_id = ?1 AND episode_id = ?2",
            rusqlite::params![title_id, episode_id],
            |row| row.get(0),
        )
        .optional()?;

    let now = now_secs();
    let transaction = conn.transaction()?;
    transaction.execute(
        "INSERT INTO playback_state
           (title_id, episode_id, position_sec, duration_sec, completed, origin, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 'manual', ?6)
         ON CONFLICT(tenant_id, title_id, episode_id) DO UPDATE SET
           position_sec = excluded.position_sec,
           duration_sec = excluded.duration_sec,
           completed = excluded.completed,
           origin = excluded.origin,
           updated_at = excluded.updated_at",
        rusqlite::params![
            title_id,
            episode_id,
            position_sec,
            duration_sec,
            i64::from(completed),
            now
        ],
    )?;

    if completed && previous_completed != Some(1) {
        transaction.execute(
            "INSERT INTO history
               (title_id, episode_id, watched_at, position_sec, duration_sec, completed, origin,
                source_id, deleted_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 1, 'manual', NULL, NULL)",
            rusqlite::params![title_id, episode_id, now, position_sec, duration_sec],
        )?;
    } else if !completed && previous_completed == Some(1) {
        transaction.execute(
            "UPDATE history SET deleted_at = ?3
             WHERE id = (
               SELECT id FROM history
               WHERE title_id = ?1 AND episode_id = ?2 AND deleted_at IS NULL
               ORDER BY watched_at DESC LIMIT 1
             )",
            rusqlite::params![title_id, episode_id, now],
        )?;
    }

    transaction.execute(
        "UPDATE library SET last_activity_at = ?2 WHERE title_id = ?1",
        rusqlite::params![title_id, now],
    )?;
    transaction.commit()?;

    load_progress_summary(conn, title_id, episode_id)
}

pub fn history_list(
    conn: &Connection,
    settings: &AppSettings,
    input: HistoryListInput,
) -> AppResult<Vec<HistoryEntryDto>> {
    let limit = input.limit.unwrap_or(50).clamp(1, 200) as i64;
    let labels = extension_source_labels(conn)?;
    let mut sql = String::from(
        "SELECT h.id, h.title_id, h.episode_id, h.watched_at, h.position_sec, h.duration_sec,
                h.completed, h.origin, e.season_number, e.episode_number, e.name, h.source_id
         FROM history h
         LEFT JOIN episodes e ON e.id = h.episode_id
         WHERE h.deleted_at IS NULL",
    );
    let mut values: Vec<Value> = Vec::new();
    if let Some(before) = input.before {
        sql.push_str(" AND h.watched_at < ?");
        values.push(Value::Integer(before));
    }
    sql.push_str(" ORDER BY h.watched_at DESC LIMIT ?");
    values.push(Value::Integer(limit));

    let mut statement = conn.prepare(&sql)?;
    let rows = statement
        .query_map(params_from_iter(values.iter()), |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, i64>(5)?,
                row.get::<_, i64>(6)? == 1,
                row.get::<_, String>(7)?,
                row.get::<_, Option<i64>>(8)?,
                row.get::<_, Option<i64>>(9)?,
                row.get::<_, Option<String>>(10)?,
                row.get::<_, Option<String>>(11)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let title_ids = rows.iter().map(|row| row.1).collect::<HashSet<_>>();
    let title_ids = title_ids.into_iter().collect::<Vec<_>>();
    let summaries = load_summaries(conn, &title_ids, &settings.region)?;
    let summary_map: HashMap<i64, TitleSummary> =
        title_ids.iter().copied().zip(summaries).collect();

    let entries = rows
        .into_iter()
        .filter_map(
            |(
                id,
                title_id,
                episode_id,
                watched_at,
                position_sec,
                duration_sec,
                completed,
                origin,
                season,
                number,
                name,
                source_id,
            )| {
                let title = summary_map.get(&title_id)?.clone();
                let episode = match (season, number) {
                    (Some(season), Some(number)) => Some(EpisodeRefDto {
                        id: episode_boundary_id(episode_id),
                        season,
                        number,
                        name: name.unwrap_or_default(),
                    }),
                    _ => None,
                };
                Some(HistoryEntryDto {
                    id: id.to_string(),
                    title_id: title.id.clone(),
                    episode_id: (episode_id > 0).then(|| episode_boundary_id(episode_id)),
                    title,
                    episode,
                    watched_at,
                    position_sec,
                    duration_sec,
                    completed,
                    origin,
                    source_label: extension_source_label(&labels, source_id.as_deref()),
                })
            },
        )
        .collect();

    Ok(entries)
}

pub fn history_clear(conn: &Connection) -> AppResult<HistoryClearResult> {
    conn.execute(
        "UPDATE history SET deleted_at = ?1 WHERE deleted_at IS NULL",
        [now_secs()],
    )?;
    Ok(HistoryClearResult {
        cleared: conn.changes() as usize,
    })
}

fn load_progress_summary(
    conn: &Connection,
    title_id: i64,
    episode_id: i64,
) -> AppResult<ProgressSummary> {
    conn.query_row(
        "SELECT ps.episode_id, e.season_number, e.episode_number, ps.position_sec,
                ps.duration_sec, ps.updated_at
         FROM playback_state ps LEFT JOIN episodes e ON e.id = ps.episode_id
         WHERE ps.title_id = ?1 AND ps.episode_id = ?2",
        rusqlite::params![title_id, episode_id],
        |row| {
            let stored_episode_id: i64 = row.get(0)?;
            let position_sec: i64 = row.get(3)?;
            let duration_sec: i64 = row.get(4)?;
            Ok(ProgressSummary {
                episode_id: (stored_episode_id > 0).then(|| episode_boundary_id(stored_episode_id)),
                season: row.get(1)?,
                episode: row.get(2)?,
                position_sec,
                duration_sec,
                percent: percent(position_sec, duration_sec),
                updated_at: row.get(5)?,
            })
        },
    )
    .map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::catalog::upsert_detail;
    use crate::db::Db;
    use crate::tmdb::models::MovieDetailRaw;
    use crate::tmdb::normalize::normalize_movie_detail;

    fn seed(db: &Db) -> (i64, String) {
        let raw: MovieDetailRaw =
            serde_json::from_str(include_str!("../../tests/fixtures/movie_detail.json"))
                .expect("fixture");
        let detail = normalize_movie_detail(&raw, "US", now_secs());
        let id = db
            .with_conn(|conn| upsert_detail(conn, &detail))
            .expect("upsert");
        (id, "tmdb:movie:550".to_string())
    }

    #[test]
    fn library_upsert_list_and_remove() {
        let db = Db::open_in_memory().expect("db");
        let (_id, boundary) = seed(&db);
        let settings = AppSettings::default();

        db.with_conn(|conn| {
            let entry = library_upsert(
                conn,
                &settings,
                LibraryUpsertInput {
                    title_id: boundary.clone(),
                    status: "watching".to_string(),
                    rating: Some(9.0),
                    favorite: Some(true),
                    notes: Some("Test note".to_string()),
                },
            )?;
            assert_eq!(entry.status, "watching");
            assert_eq!(entry.title_id, boundary);
            assert_eq!(
                entry.title.as_ref().map(|title| title.title.as_str()),
                Some("Fight Club")
            );

            let all = library_list(conn, &settings, LibraryListInput::default())?;
            assert_eq!(all.len(), 1);
            let filtered = library_list(
                conn,
                &settings,
                LibraryListInput {
                    status: Some("completed".to_string()),
                    ..LibraryListInput::default()
                },
            )?;
            assert!(filtered.is_empty());

            library_remove(conn, &boundary)?;
            let all = library_list(conn, &settings, LibraryListInput::default())?;
            assert!(all.is_empty());
            Ok(())
        })
        .expect("library test");
    }

    #[test]
    fn progress_writes_history_and_completion() {
        let db = Db::open_in_memory().expect("db");
        let (_id, boundary) = seed(&db);
        let settings = AppSettings::default();

        db.with_conn(|conn| {
            let progress = progress_set(
                conn,
                &settings,
                ProgressSetInput {
                    title_id: boundary.clone(),
                    episode_id: None,
                    position_sec: 90,
                    duration_sec: 100,
                    completed: None,
                },
            )?;
            assert_eq!(progress.percent, 90);
            let history = history_list(conn, &settings, HistoryListInput::default())?;
            assert_eq!(history.len(), 1);
            assert!(history[0].completed);

            let progress = progress_set(
                conn,
                &settings,
                ProgressSetInput {
                    title_id: boundary,
                    episode_id: None,
                    position_sec: 89,
                    duration_sec: 100,
                    completed: Some(false),
                },
            )?;
            assert_eq!(progress.percent, 89);
            let history = history_list(conn, &settings, HistoryListInput::default())?;
            assert!(history.is_empty());

            let cleared = history_clear(conn)?;
            assert_eq!(cleared.cleared, 0);
            Ok(())
        })
        .expect("progress test");
    }

    #[test]
    fn history_resolves_extension_source_label() {
        let db = Db::open_in_memory().expect("db");
        let (id, _boundary) = seed(&db);
        let settings = AppSettings::default();

        db.with_conn(|conn| {
            seed_extension(conn, "app.marquee.youplex", "Youplex sources")?;
            conn.execute(
                "INSERT INTO history
                   (title_id, episode_id, watched_at, position_sec, duration_sec, completed,
                    origin, source_id, deleted_at)
                 VALUES (?1, 0, ?2, 100, 100, 1, 'player', 'app.marquee.youplex', NULL)",
                rusqlite::params![id, now_secs()],
            )?;

            let entries = history_list(conn, &settings, HistoryListInput::default())?;
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].origin, "player");
            assert_eq!(entries[0].source_label.as_deref(), Some("Youplex sources"));
            Ok(())
        })
        .expect("history label test");
    }

    fn seed_series(db: &Db) -> (i64, String) {
        db.with_conn(|conn| {
            let now = now_secs();
            conn.execute(
                "INSERT INTO titles
                   (kind, title, sort_title, year, runtime_min, status, metadata_json, fetched_at,
                    updated_at)
                 VALUES ('series', 'Test Show', 'test show', 2024, 45, 'Returning series',
                         '{\"episodeCount\":2}', ?1, ?1)",
                [now],
            )?;
            let id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO external_ids
                   (title_id, source, external_id, kind, is_primary, confidence, season_offset,
                    episode_offset, updated_at)
                 VALUES (?1, 'tmdb', '900', 'tv', 1, 1.0, 0, 0, ?2)",
                rusqlite::params![id, now],
            )?;
            for number in 1..=2 {
                conn.execute(
                    "INSERT INTO episodes
                       (title_id, season_number, episode_number, name, updated_at)
                     VALUES (?1, 1, ?2, ?3, ?4)",
                    rusqlite::params![id, number, format!("Episode {number}"), now],
                )?;
            }
            Ok((id, "tmdb:tv:900".to_string()))
        })
        .expect("series seed")
    }

    #[test]
    fn continue_list_keeps_one_row_per_title_and_advances() {
        let db = Db::open_in_memory().expect("db");
        let (id, boundary) = seed_series(&db);
        let settings = AppSettings::default();

        db.with_conn(|conn| {
            library_upsert(
                conn,
                &settings,
                LibraryUpsertInput {
                    title_id: boundary.clone(),
                    status: "watching".to_string(),
                    rating: None,
                    favorite: None,
                    notes: None,
                },
            )?;
            let episodes = conn
                .prepare(
                    "SELECT id FROM episodes WHERE title_id = ?1 ORDER BY season_number, episode_number",
                )?
                .query_map([id], |row| row.get::<_, i64>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            assert_eq!(episodes.len(), 2);

            progress_set(
                conn,
                &settings,
                ProgressSetInput {
                    title_id: boundary.clone(),
                    episode_id: Some(format!("episode:{}", episodes[0])),
                    position_sec: 100,
                    duration_sec: 100,
                    completed: None,
                },
            )?;

            let entries = continue_list(conn, &settings, ContinueListInput::default())?;
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].title.id, boundary);
            assert_eq!(entries[0].total_episodes, 2);
            assert_eq!(entries[0].last_source, "manual");
            assert_eq!(
                entries[0].next_episode.as_ref().map(|next| next.episode),
                Some(2)
            );

            progress_set(
                conn,
                &settings,
                ProgressSetInput {
                    title_id: boundary,
                    episode_id: Some(format!("episode:{}", episodes[1])),
                    position_sec: 10,
                    duration_sec: 100,
                    completed: Some(false),
                },
            )?;

            let entries = continue_list(conn, &settings, ContinueListInput::default())?;
            assert_eq!(entries.len(), 1, "one card per title");
            assert_eq!(
                entries[0].progress.as_ref().and_then(|progress| progress.episode),
                Some(2)
            );
            assert_eq!(
                entries[0].next_episode.as_ref().map(|next| next.episode),
                Some(2)
            );
            Ok(())
        })
        .expect("continue test");
    }

    #[test]
    fn continue_list_excludes_completed_titles_by_default() {
        let db = Db::open_in_memory().expect("db");
        let (_id, boundary) = seed(&db);
        let settings = AppSettings::default();

        db.with_conn(|conn| {
            library_upsert(
                conn,
                &settings,
                LibraryUpsertInput {
                    title_id: boundary.clone(),
                    status: "watching".to_string(),
                    rating: None,
                    favorite: None,
                    notes: None,
                },
            )?;
            progress_set(
                conn,
                &settings,
                ProgressSetInput {
                    title_id: boundary,
                    episode_id: None,
                    position_sec: 100,
                    duration_sec: 100,
                    completed: Some(true),
                },
            )?;

            assert!(continue_list(conn, &settings, ContinueListInput::default())?.is_empty());
            let included = continue_list(
                conn,
                &settings,
                ContinueListInput {
                    include_completed: Some(true),
                    limit: None,
                },
            )?;
            assert_eq!(included.len(), 1);
            Ok(())
        })
        .expect("completion test");
    }

    fn seed_extension(conn: &Connection, id: &str, name: &str) -> AppResult<()> {
        let now = now_secs();
        conn.execute(
            "INSERT INTO extensions
               (id, name, version, api_version, manifest_json, code, code_sha256,
                trust, enabled, installed_at, updated_at)
             VALUES (?1, ?2, '1.0.0', '1', '{}', X'', 'sha256', 'community', 1, ?3, ?3)",
            rusqlite::params![id, name, now],
        )?;
        Ok(())
    }

    #[test]
    fn continue_list_includes_playback_without_library_row_and_resolves_source() {
        let db = Db::open_in_memory().expect("db");
        let (id, boundary) = seed_series(&db);
        let settings = AppSettings::default();

        db.with_conn(|conn| {
            seed_extension(conn, "app.marquee.youplex", "Youplex sources")?;
            let library_count: i64 =
                conn.query_row("SELECT COUNT(*) FROM library", [], |row| row.get(0))?;
            assert_eq!(library_count, 0);
            let episode_id: i64 = conn.query_row(
                "SELECT id FROM episodes WHERE title_id = ?1 ORDER BY season_number, episode_number LIMIT 1",
                [id],
                |row| row.get(0),
            )?;
            let now = now_secs();
            conn.execute(
                "INSERT INTO playback_state
                   (title_id, episode_id, position_sec, duration_sec, completed, origin, updated_at)
                 VALUES (?1, ?2, 30, 100, 0, 'player', ?3)",
                rusqlite::params![id, episode_id, now],
            )?;
            conn.execute(
                "INSERT INTO history
                   (title_id, episode_id, watched_at, position_sec, duration_sec, completed,
                    origin, source_id, deleted_at)
                 VALUES (?1, ?2, ?3, 30, 100, 0, 'player', 'app.marquee.youplex', NULL)",
                rusqlite::params![id, episode_id, now],
            )?;

            let entries = continue_list(conn, &settings, ContinueListInput::default())?;
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].title.id, boundary);
            assert_eq!(entries[0].last_source, "player");
            assert_eq!(entries[0].source_label.as_deref(), Some("Youplex sources"));
            assert!(entries[0].next_episode.is_some());
            Ok(())
        })
        .expect("no-library continue test");
    }

    #[test]
    fn continue_list_excludes_completed_title_without_library_row() {
        let db = Db::open_in_memory().expect("db");
        let (id, boundary) = seed(&db);
        let settings = AppSettings::default();

        db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO playback_state
                   (title_id, episode_id, position_sec, duration_sec, completed, origin, updated_at)
                 VALUES (?1, 0, 100, 100, 1, 'player', ?2)",
                rusqlite::params![id, now_secs()],
            )?;

            assert!(continue_list(conn, &settings, ContinueListInput::default())?.is_empty());
            let included = continue_list(
                conn,
                &settings,
                ContinueListInput {
                    include_completed: Some(true),
                    limit: None,
                },
            )?;
            assert_eq!(included.len(), 1);
            assert_eq!(included[0].title.id, boundary);
            assert_eq!(included[0].source_label, None);
            Ok(())
        })
        .expect("completed without library test");
    }

    #[test]
    fn up_next_includes_in_progress_series_without_a_library_row() {
        let db = Db::open_in_memory().expect("db");
        let (id, boundary) = seed_series(&db);
        let settings = AppSettings::default();

        db.with_conn(|conn| {
            seed_extension(conn, "app.marquee.youplex.aether", "Youplex Aether")?;
            let episodes = conn
                .prepare(
                    "SELECT id FROM episodes WHERE title_id = ?1 ORDER BY season_number, episode_number",
                )?
                .query_map([id], |row| row.get::<_, i64>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            assert_eq!(episodes.len(), 2);

            let now = now_secs();
            conn.execute(
                "INSERT INTO playback_state
                   (title_id, episode_id, position_sec, duration_sec, completed, origin, updated_at)
                 VALUES (?1, ?2, 100, 100, 1, 'player', ?3)",
                rusqlite::params![id, episodes[0], now + 2],
            )?;
            conn.execute(
                "INSERT INTO playback_state
                   (title_id, episode_id, position_sec, duration_sec, completed, origin, updated_at)
                 VALUES (?1, ?2, 25, 100, 0, 'player', ?3)",
                rusqlite::params![id, episodes[1], now + 1],
            )?;
            conn.execute(
                "INSERT INTO history
                   (title_id, episode_id, watched_at, position_sec, duration_sec, completed,
                    origin, source_id, deleted_at)
                 VALUES (?1, ?2, ?3, 100, 100, 1, 'player', 'app.marquee.youplex.aether', NULL)",
                rusqlite::params![id, episodes[0], now + 2],
            )?;

            let entries = continue_list(conn, &settings, ContinueListInput::default())?;
            assert_eq!(entries.len(), 1, "one card per title");
            assert_eq!(entries[0].title.id, boundary);
            assert_eq!(
                entries[0].next_episode.as_ref().map(|next| next.episode),
                Some(2)
            );
            assert_eq!(entries[0].source_label.as_deref(), Some("Youplex Aether"));
            Ok(())
        })
        .expect("up next test");
    }

    #[test]
    fn progress_rejects_bad_values() {
        let db = Db::open_in_memory().expect("db");
        let (_id, boundary) = seed(&db);
        let settings = AppSettings::default();
        db.with_conn(|conn| {
            let error = progress_set(
                conn,
                &settings,
                ProgressSetInput {
                    title_id: boundary,
                    episode_id: None,
                    position_sec: -1,
                    duration_sec: 100,
                    completed: None,
                },
            )
            .expect_err("negative position");
            assert_eq!(error.code, crate::error::ErrorCode::Validation);
            Ok(())
        })
        .expect("validation test");
    }
}
