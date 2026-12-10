-- QuickJS provider extensions. The package code never touches the filesystem:
-- it is stored as bytes in this table and evaluated in an isolated runtime.

CREATE TABLE extensions (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  version TEXT NOT NULL,
  api_version TEXT NOT NULL,
  kind TEXT NOT NULL DEFAULT 'provider' CHECK (kind IN ('provider')),
  manifest_json TEXT NOT NULL,
  code BLOB NOT NULL,
  code_sha256 TEXT NOT NULL,
  trust TEXT NOT NULL CHECK (trust IN ('builtin','verified','community','local')),
  enabled INTEGER NOT NULL DEFAULT 0 CHECK (enabled IN (0,1)),
  storage_kb INTEGER NOT NULL DEFAULT 256 CHECK (storage_kb BETWEEN 1 AND 1024),
  installed_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  last_error TEXT,
  last_health_at INTEGER,
  last_health_ok INTEGER CHECK (last_health_ok IN (0,1)),
  last_health_message TEXT
) STRICT;

CREATE TABLE extension_storage (
  extension_id TEXT NOT NULL REFERENCES extensions(id) ON DELETE CASCADE,
  key TEXT NOT NULL,
  value BLOB NOT NULL,
  value_bytes INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  PRIMARY KEY (extension_id, key)
) STRICT;

CREATE TABLE extension_logs (
  id INTEGER PRIMARY KEY,
  extension_id TEXT NOT NULL REFERENCES extensions(id) ON DELETE CASCADE,
  level TEXT NOT NULL CHECK (level IN ('info','warn','error')),
  message TEXT NOT NULL,
  context_json TEXT,
  created_at INTEGER NOT NULL
) STRICT;

CREATE INDEX idx_ext_logs ON extension_logs(extension_id, created_at DESC);
