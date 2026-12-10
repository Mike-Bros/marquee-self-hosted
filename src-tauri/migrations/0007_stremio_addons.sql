-- User installed Stremio addons. Each row holds one validated manifest and the
-- manifest URL the user entered. Stream URLs are never stored here. They are
-- fetched live from the addon and validated on every streams call.
--
-- The addon id is the manifest id. The manifest URL is unique so the same
-- addon cannot be added twice under two rows.

CREATE TABLE stremio_addons (
  id TEXT PRIMARY KEY,
  manifest_url TEXT NOT NULL UNIQUE,
  name TEXT NOT NULL,
  version TEXT NOT NULL,
  manifest_json TEXT NOT NULL,
  resources_json TEXT NOT NULL,
  types_json TEXT NOT NULL,
  prefixes_json TEXT NOT NULL,
  enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
  installed_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
) STRICT;

CREATE TABLE stremio_addon_logs (
  id INTEGER PRIMARY KEY,
  addon_id TEXT NOT NULL REFERENCES stremio_addons(id) ON DELETE CASCADE,
  level TEXT NOT NULL CHECK (level IN ('info', 'warn', 'error')),
  message TEXT NOT NULL,
  created_at INTEGER NOT NULL
) STRICT;

CREATE INDEX idx_stremio_addon_logs ON stremio_addon_logs(addon_id, created_at DESC);
