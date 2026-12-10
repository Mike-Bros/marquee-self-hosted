//! The `anime_entry_map` cache. Rows are written only after the AniList chain
//! validated against the local season counts, and they never override the
//! local season rows: `flat_episode_for` stays the source of truth.

use rusqlite::Connection;

use crate::anilist::resolver::AnimeEntry;
use crate::error::AppResult;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedAnimeMap {
    pub entries: Vec<AnimeEntry>,
    pub updated_at: i64,
}

pub fn load(conn: &Connection, title_id: i64) -> AppResult<Option<CachedAnimeMap>> {
    let mut statement = conn.prepare(
        "SELECT entry_order, anilist_id, flat_start, flat_end, title_english,
                title_romaji, title_native, synonyms_json, episodes, season_year,
                updated_at
           FROM anime_entry_map
          WHERE title_id = ?1
          ORDER BY entry_order ASC",
    )?;
    let rows = statement.query_map([title_id], |row| {
        let synonyms_json: String = row.get(7)?;
        Ok((
            AnimeEntry {
                entry_order: row.get(0)?,
                anilist_id: row.get(1)?,
                flat_start: row.get(2)?,
                flat_end: row.get(3)?,
                title_english: row.get(4)?,
                title_romaji: row.get(5)?,
                title_native: row.get(6)?,
                synonyms: serde_json::from_str(&synonyms_json).unwrap_or_default(),
                episodes: row.get(8)?,
                season_year: row.get(9)?,
            },
            row.get::<_, i64>(10)?,
        ))
    })?;
    let mut entries = Vec::new();
    let mut updated_at = 0i64;
    for row in rows {
        let (entry, row_updated_at) = row?;
        updated_at = updated_at.max(row_updated_at);
        entries.push(entry);
    }
    if entries.is_empty() {
        return Ok(None);
    }
    entries.sort_by_key(|entry| entry.entry_order);
    Ok(Some(CachedAnimeMap {
        entries,
        updated_at,
    }))
}

/// Replace one title's map in a single transaction. A failed write leaves the
/// previous rows intact.
pub fn store(
    conn: &mut Connection,
    title_id: i64,
    entries: &[AnimeEntry],
    updated_at: i64,
) -> AppResult<()> {
    let transaction = conn.transaction()?;
    transaction.execute(
        "DELETE FROM anime_entry_map WHERE title_id = ?1",
        [title_id],
    )?;
    {
        let mut statement = transaction.prepare(
            "INSERT INTO anime_entry_map
               (title_id, entry_order, anilist_id, flat_start, flat_end, title_english,
                title_romaji, title_native, synonyms_json, episodes, season_year, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        )?;
        for entry in entries {
            let synonyms_json = serde_json::to_string(&entry.synonyms)?;
            statement.execute(rusqlite::params![
                title_id,
                entry.entry_order,
                entry.anilist_id,
                entry.flat_start,
                entry.flat_end,
                entry.title_english,
                entry.title_romaji,
                entry.title_native,
                synonyms_json,
                entry.episodes,
                entry.season_year,
                updated_at,
            ])?;
        }
    }
    transaction.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    fn entry(order: i64, id: i64, start: i64, end: i64) -> AnimeEntry {
        AnimeEntry {
            entry_order: order,
            anilist_id: id,
            flat_start: start,
            flat_end: end,
            title_english: Some(format!("Entry {id}")),
            title_romaji: None,
            title_native: None,
            synonyms: vec!["Alias".to_string()],
            episodes: Some(end - start + 1),
            season_year: Some(2004),
        }
    }

    #[test]
    fn cache_round_trip_and_replace() {
        let db = Db::open_in_memory().expect("db");
        db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO titles (id, kind, title, sort_title, year, fetched_at, updated_at)
                 VALUES (7, 'anime', 'Bleach', 'bleach', 2004, 0, 0)",
                [],
            )?;
            let first = vec![entry(1, 269, 1, 366), entry(2, 116674, 367, 379)];
            store(conn, 7, &first, 100)?;
            let loaded = load(conn, 7)?.expect("rows");
            assert_eq!(loaded.entries, first);
            assert_eq!(loaded.updated_at, 100);
            assert_eq!(loaded.entries.last().map(|entry| entry.flat_end), Some(379));

            let second = vec![entry(1, 269, 1, 416)];
            store(conn, 7, &second, 200)?;
            let loaded = load(conn, 7)?.expect("replaced rows");
            assert_eq!(loaded.entries, second);
            assert_eq!(loaded.updated_at, 200);
            Ok::<_, crate::error::AppError>(())
        })
        .expect("cache");
    }
}
