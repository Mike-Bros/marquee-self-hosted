-- Media servers hold connection metadata only. Access tokens live in Windows
-- Credential Manager under a per-server user key, never in SQLite.

CREATE TABLE media_servers (
  id TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('jellyfin')),
  name TEXT NOT NULL,
  base_url TEXT NOT NULL,
  user_id TEXT NOT NULL,
  user_name TEXT,
  server_version TEXT,
  created_at INTEGER NOT NULL,
  last_seen_at INTEGER
) STRICT;

CREATE INDEX idx_media_servers_kind ON media_servers(kind);

CREATE TABLE media_items (
  id INTEGER PRIMARY KEY,
  server_id TEXT NOT NULL REFERENCES media_servers(id) ON DELETE CASCADE,
  item_id TEXT NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('movie','series','season','episode','view','folder')),
  title TEXT NOT NULL,
  year INTEGER,
  overview TEXT,
  poster_url TEXT,
  backdrop_url TEXT,
  runtime_sec INTEGER,
  parent_id TEXT,
  series_id TEXT,
  season_number INTEGER,
  episode_number INTEGER,
  played_percent REAL,
  last_synced_at INTEGER NOT NULL,
  UNIQUE (server_id, item_id)
) STRICT;

CREATE INDEX idx_media_items_parent ON media_items(server_id, parent_id);
CREATE INDEX idx_media_items_kind ON media_items(server_id, kind);
CREATE INDEX idx_media_items_title ON media_items(server_id, title);
