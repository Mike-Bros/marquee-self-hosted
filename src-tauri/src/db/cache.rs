use rusqlite::{Connection, OptionalExtension};

use crate::error::AppResult;

#[derive(Debug, Clone)]
pub struct CacheRow {
    pub key: String,
    pub kind: String,
    pub body: String,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub status: Option<i64>,
    pub fetched_at: i64,
    pub expires_at: i64,
}

impl CacheRow {
    pub fn is_fresh(&self, now: i64) -> bool {
        now < self.expires_at
    }
}

pub fn get(conn: &Connection, key: &str) -> AppResult<Option<CacheRow>> {
    conn.query_row(
        "SELECT key, kind, body, etag, last_modified, status, fetched_at, expires_at
         FROM api_cache WHERE key = ?1",
        [key],
        |row| {
            Ok(CacheRow {
                key: row.get(0)?,
                kind: row.get(1)?,
                body: row.get(2)?,
                etag: row.get(3)?,
                last_modified: row.get(4)?,
                status: row.get(5)?,
                fetched_at: row.get(6)?,
                expires_at: row.get(7)?,
            })
        },
    )
    .optional()
    .map_err(Into::into)
}

pub fn put(conn: &Connection, row: &CacheRow) -> AppResult<()> {
    conn.execute(
        "INSERT INTO api_cache
           (key, kind, body, etag, last_modified, status, fetched_at, expires_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT(key) DO UPDATE SET
           kind = excluded.kind,
           body = excluded.body,
           etag = excluded.etag,
           last_modified = excluded.last_modified,
           status = excluded.status,
           fetched_at = excluded.fetched_at,
           expires_at = excluded.expires_at",
        rusqlite::params![
            row.key,
            row.kind,
            row.body,
            row.etag,
            row.last_modified,
            row.status,
            row.fetched_at,
            row.expires_at
        ],
    )?;
    Ok(())
}

pub fn touch(conn: &Connection, key: &str, fetched_at: i64, expires_at: i64) -> AppResult<()> {
    conn.execute(
        "UPDATE api_cache SET fetched_at = ?2, expires_at = ?3 WHERE key = ?1",
        rusqlite::params![key, fetched_at, expires_at],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    #[test]
    fn cache_round_trip_and_freshness() {
        let db = Db::open_in_memory().expect("db");
        db.with_conn(|conn| {
            let row = CacheRow {
                key: "tmdb:/trending/movie/day?page=1".to_string(),
                kind: "trending".to_string(),
                body: "{\"results\":[]}".to_string(),
                etag: Some("\"abc\"".to_string()),
                last_modified: None,
                status: Some(200),
                fetched_at: 100,
                expires_at: 200,
            };
            put(conn, &row)?;
            let loaded = get(conn, &row.key)?.expect("cache row");
            assert_eq!(loaded.body, row.body);
            assert_eq!(loaded.etag.as_deref(), Some("\"abc\""));
            assert!(loaded.is_fresh(150));
            assert!(!loaded.is_fresh(200));

            touch(conn, &row.key, 300, 400)?;
            let touched = get(conn, &row.key)?.expect("touched row");
            assert_eq!(touched.fetched_at, 300);
            assert_eq!(touched.expires_at, 400);
            Ok(())
        })
        .expect("cache test");
    }
}
