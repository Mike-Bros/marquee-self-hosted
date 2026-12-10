-- Plex joins the shared media server store. The server id and every Plex
-- rating key stay TEXT, and the Plex token stays in Windows Credential Manager
-- under plex:<serverId>.
--
-- SQLite cannot widen a CHECK constraint in place. The server table is rebuilt
-- while the cached items and playback rows are copied aside and restored, so a
-- user with a connected Jellyfin server keeps positions and cached pages.

CREATE TEMP TABLE media_items_backup AS SELECT * FROM media_items;
CREATE TEMP TABLE media_playback_backup AS SELECT * FROM media_playback;

CREATE TABLE media_servers_new (
  id TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('jellyfin', 'plex')),
  name TEXT NOT NULL,
  base_url TEXT NOT NULL,
  user_id TEXT NOT NULL,
  user_name TEXT,
  server_version TEXT,
  movie_libraries INTEGER,
  show_libraries INTEGER,
  created_at INTEGER NOT NULL,
  last_seen_at INTEGER
) STRICT;

INSERT INTO media_servers_new
  (id, kind, name, base_url, user_id, user_name, server_version,
   movie_libraries, show_libraries, created_at, last_seen_at)
SELECT id, kind, name, base_url, user_id, user_name, server_version,
       NULL, NULL, created_at, last_seen_at
FROM media_servers;

DROP TABLE media_servers;

ALTER TABLE media_servers_new RENAME TO media_servers;

INSERT INTO media_items
  (id, server_id, item_id, kind, title, year, overview, poster_url,
   backdrop_url, runtime_sec, parent_id, series_id, season_number,
   episode_number, played_percent, last_synced_at)
SELECT id, server_id, item_id, kind, title, year, overview, poster_url,
       backdrop_url, runtime_sec, parent_id, series_id, season_number,
       episode_number, played_percent, last_synced_at
FROM media_items_backup;

INSERT INTO media_playback
  (server_id, item_id, position_sec, duration_sec, played, play_session_id,
   updated_at)
SELECT server_id, item_id, position_sec, duration_sec, played,
       play_session_id, updated_at
FROM media_playback_backup;

DROP TABLE media_items_backup;
DROP TABLE media_playback_backup;

ALTER TABLE media_items ADD COLUMN library_type TEXT;

CREATE INDEX idx_media_servers_kind ON media_servers(kind);
