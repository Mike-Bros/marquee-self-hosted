-- Last known playback position per Jellyfin item. This is a local cache so
-- Continue and Resume survive an app restart even when the server cannot be
-- reached. It holds no token and no stream URL.

CREATE TABLE media_playback (
  server_id TEXT NOT NULL REFERENCES media_servers(id) ON DELETE CASCADE,
  item_id TEXT NOT NULL,
  position_sec INTEGER NOT NULL DEFAULT 0 CHECK (position_sec >= 0),
  duration_sec INTEGER NOT NULL DEFAULT 0 CHECK (duration_sec >= 0),
  played INTEGER NOT NULL DEFAULT 0 CHECK (played IN (0, 1)),
  play_session_id TEXT,
  updated_at INTEGER NOT NULL,
  PRIMARY KEY (server_id, item_id)
) STRICT;

CREATE INDEX idx_media_playback_updated ON media_playback(updated_at DESC);
