use rusqlite::Connection;

use crate::db::now_secs;
use crate::error::AppResult;

struct Migration {
    version: i64,
    note: &'static str,
    sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        note: "core schema",
        sql: include_str!("../../migrations/0001_init.sql"),
    },
    Migration {
        version: 2,
        note: "curated providers and sources",
        sql: include_str!("../../migrations/0002_seed.sql"),
    },
    Migration {
        version: 3,
        note: "media servers and cached media items",
        sql: include_str!("../../migrations/0003_media_servers.sql"),
    },
    Migration {
        version: 4,
        note: "local Jellyfin playback positions",
        sql: include_str!("../../migrations/0004_media_playback.sql"),
    },
    Migration {
        version: 5,
        note: "QuickJS extension packages, storage and logs",
        sql: include_str!("../../migrations/0005_extensions.sql"),
    },
    Migration {
        version: 6,
        note: "Plex media servers and library section types",
        sql: include_str!("../../migrations/0006_plex_servers.sql"),
    },
    Migration {
        version: 7,
        note: "user installed Stremio addons and addon logs",
        sql: include_str!("../../migrations/0007_stremio_addons.sql"),
    },
    Migration {
        version: 8,
        note: "cached AniList entry map for anime episode numbering",
        sql: include_str!("../../migrations/0008_anime_entry_map.sql"),
    },
    Migration {
        version: 9,
        note: "users, tenants and per-user scoping of user-owned tables",
        sql: include_str!("../../migrations/0009_tenants.sql"),
    },
];

#[cfg(test)]
pub fn latest_version() -> i64 {
    MIGRATIONS.last().map(|item| item.version).unwrap_or(0)
}

/// Apply checked-in migrations in order. Each migration and its audit row
/// commit in one transaction. Running this twice is a no-op.
pub fn migrate(conn: &mut Connection) -> AppResult<i64> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
           version INTEGER PRIMARY KEY,
           applied_at INTEGER NOT NULL,
           note TEXT
         ) STRICT;",
    )?;

    let mut applied: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;

    for migration in MIGRATIONS {
        let recorded: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM schema_migrations WHERE version = ?1)",
            [migration.version],
            |row| row.get(0),
        )?;

        if migration.version <= applied {
            if !recorded {
                conn.execute(
                    "INSERT OR IGNORE INTO schema_migrations (version, applied_at, note)
                     VALUES (?1, ?2, ?3)",
                    rusqlite::params![migration.version, now_secs(), migration.note],
                )?;
            }
            continue;
        }

        let transaction = conn.transaction()?;
        transaction.execute_batch(migration.sql)?;
        transaction.execute(
            "INSERT INTO schema_migrations (version, applied_at, note) VALUES (?1, ?2, ?3)",
            rusqlite::params![migration.version, now_secs(), migration.note],
        )?;
        transaction.pragma_update(None, "user_version", migration.version)?;
        transaction.commit()?;
        applied = migration.version;
    }

    let version_text = applied.to_string();
    conn.execute(
        "INSERT INTO app_meta (key, value) VALUES ('schema_version', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [version_text],
    )?;

    Ok(applied)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_are_idempotent() {
        let mut conn = Connection::open_in_memory().expect("memory db");
        let first = migrate(&mut conn).expect("first migration");
        let second = migrate(&mut conn).expect("second migration");
        assert_eq!(first, latest_version());
        assert_eq!(second, latest_version());

        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM schema_migrations", [], |row| {
                row.get(0)
            })
            .expect("audit rows");
        assert_eq!(count, latest_version());
    }

    #[test]
    fn core_tables_exist() {
        let mut conn = Connection::open_in_memory().expect("memory db");
        migrate(&mut conn).expect("migration");

        for table in [
            "app_meta",
            "settings",
            "titles",
            "external_ids",
            "seasons",
            "episodes",
            "library",
            "playback_state",
            "history",
            "providers",
            "offers",
            "sources",
            "api_cache",
            "media_servers",
            "media_items",
            "media_playback",
            "extensions",
            "extension_storage",
            "extension_logs",
            "stremio_addons",
            "stremio_addon_logs",
            "anime_entry_map",
            "users",
            "tenants",
            "tenant_members",
        ] {
            let exists: bool = conn
                .query_row(
                    "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
                    [table],
                    |row| row.get(0),
                )
                .expect("table lookup");
            assert!(exists, "missing table {table}");
        }
    }

    #[test]
    fn seed_is_idempotent() {
        let mut conn = Connection::open_in_memory().expect("memory db");
        migrate(&mut conn).expect("migration");
        let providers: i64 = conn
            .query_row("SELECT COUNT(*) FROM providers", [], |row| row.get(0))
            .expect("provider count");
        assert_eq!(providers, 11);
        let tmdb_sources: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sources WHERE id = 'tmdb'",
                [],
                |row| row.get(0),
            )
            .expect("source count");
        assert_eq!(tmdb_sources, 1);
    }

    fn apply_through(conn: &mut Connection, version: i64) {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
               version INTEGER PRIMARY KEY,
               applied_at INTEGER NOT NULL,
               note TEXT
             ) STRICT;",
        )
        .expect("audit table");
        for migration in MIGRATIONS.iter().filter(|item| item.version <= version) {
            conn.execute_batch(migration.sql)
                .unwrap_or_else(|error| panic!("migration {}: {error}", migration.version));
            conn.execute(
                "INSERT INTO schema_migrations (version, applied_at, note) VALUES (?1, ?2, ?3)",
                rusqlite::params![migration.version, now_secs(), migration.note],
            )
            .expect("audit row");
        }
        conn.pragma_update(None, "user_version", version)
            .expect("schema version");
    }

    #[test]
    fn plex_migration_keeps_jellyfin_rows_and_allows_the_new_kind() {
        let mut conn = Connection::open_in_memory().expect("memory db");
        conn.execute_batch("PRAGMA foreign_keys = ON;").expect("fk");
        apply_through(&mut conn, 5);

        conn.execute(
            "INSERT INTO media_servers
               (id, kind, name, base_url, user_id, user_name, server_version,
                created_at, last_seen_at)
             VALUES ('jf_old', 'jellyfin', 'Living Room', 'http://192.168.50.20:8096',
                     'user-1', 'alex', '10.10.7', 100, 200)",
            [],
        )
        .expect("old server");
        conn.execute(
            "INSERT INTO media_items
               (server_id, item_id, kind, title, year, overview, poster_url,
                backdrop_url, runtime_sec, parent_id, series_id, season_number,
                episode_number, played_percent, last_synced_at)
             VALUES ('jf_old', 'movie-1', 'movie', 'A Film', 2024, 'A quiet film.',
                     NULL, NULL, 7200, 'view-1', NULL, NULL, NULL, 12.5, 300)",
            [],
        )
        .expect("old item");
        conn.execute(
            "INSERT INTO media_playback
               (server_id, item_id, position_sec, duration_sec, played, play_session_id, updated_at)
             VALUES ('jf_old', 'movie-1', 120, 7200, 0, 'play-1', 400)",
            [],
        )
        .expect("old playback");

        migrate(&mut conn).expect("migrate to six");

        let (kind, name): (String, String) = conn
            .query_row(
                "SELECT kind, name FROM media_servers WHERE id = 'jf_old'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("server survives");
        assert_eq!(kind, "jellyfin");
        assert_eq!(name, "Living Room");
        let item_title: String = conn
            .query_row(
                "SELECT title FROM media_items WHERE server_id = 'jf_old' AND item_id = 'movie-1'",
                [],
                |row| row.get(0),
            )
            .expect("item survives");
        assert_eq!(item_title, "A Film");
        let position: i64 = conn
            .query_row(
                "SELECT position_sec FROM media_playback
                 WHERE server_id = 'jf_old' AND item_id = 'movie-1'",
                [],
                |row| row.get(0),
            )
            .expect("playback survives");
        assert_eq!(position, 120);

        conn.execute(
            "INSERT INTO media_servers
               (id, kind, name, base_url, user_id, created_at, movie_libraries, show_libraries)
             VALUES ('px_new', 'plex', 'Plex', 'http://192.168.50.30:32400',
                     'machine-1', 500, 2, 1)",
            [],
        )
        .expect("plex server");
        let kind: String = conn
            .query_row(
                "SELECT kind FROM media_servers WHERE id = 'px_new'",
                [],
                |row| row.get(0),
            )
            .expect("plex kind");
        assert_eq!(kind, "plex");
    }
}
