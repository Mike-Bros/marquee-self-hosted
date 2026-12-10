-- Multi-user identity and tenant base. Remote-User subjects resolve to one
-- user row and one tenant, and every user-owned table carries that scope.
--
-- One tenant per user is the landing shape, not a schema rule: tenant_members
-- is many to many, so a household tenant can later hold several users without
-- another migration.
--
-- Scope column 1 (user 1, tenant 1) is the reserved maintenance scope for rows
-- written before any identity existed. It is not a tenant for any person: the
-- maintenance user has no tenant membership, so a request subject can never
-- resolve to it. The first owner claim adopts those rows into the owner scope.
-- Legacy copied code that has no per-request identity keeps writing there.

CREATE TABLE users (
  id INTEGER PRIMARY KEY,
  subject TEXT NOT NULL,
  role TEXT NOT NULL CHECK (role IN ('owner', 'member')),
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
) STRICT;

CREATE UNIQUE INDEX idx_users_subject ON users(subject);

-- At most one install owner. A role change can transfer ownership, never add
-- a second owner.
CREATE UNIQUE INDEX idx_users_single_owner ON users(role) WHERE role = 'owner';

CREATE TABLE tenants (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
) STRICT;

CREATE TABLE tenant_members (
  tenant_id INTEGER NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
  user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  created_at INTEGER NOT NULL,
  PRIMARY KEY (tenant_id, user_id)
) STRICT;

CREATE INDEX idx_tenant_members_user ON tenant_members(user_id, tenant_id);

INSERT INTO users (id, subject, role, created_at, updated_at)
VALUES (1, 'maintenance:local', 'member',
        CAST(strftime('%s', 'now') AS INTEGER), CAST(strftime('%s', 'now') AS INTEGER));

INSERT INTO tenants (id, name, created_at, updated_at)
VALUES (1, 'Maintenance',
        CAST(strftime('%s', 'now') AS INTEGER), CAST(strftime('%s', 'now') AS INTEGER));

-- Settings are personal preferences, so they are keyed by user.
CREATE TABLE settings_new (
  user_id INTEGER NOT NULL DEFAULT 1 REFERENCES users(id),
  key TEXT NOT NULL,
  value_json TEXT NOT NULL,
  updated_at INTEGER NOT NULL,
  PRIMARY KEY (user_id, key)
) STRICT;

INSERT INTO settings_new (user_id, key, value_json, updated_at)
SELECT 1, key, value_json, updated_at FROM settings;

DROP TABLE settings;

ALTER TABLE settings_new RENAME TO settings;

-- Library rows belong to the tenant, so a household can share one library.
CREATE TABLE library_new (
  tenant_id INTEGER NOT NULL DEFAULT 1 REFERENCES tenants(id),
  title_id INTEGER NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
  status TEXT NOT NULL CHECK (status IN ('planned', 'watching', 'paused', 'completed', 'dropped')),
  rating REAL CHECK (rating IS NULL OR (rating >= 0 AND rating <= 10)),
  favorite INTEGER NOT NULL DEFAULT 0 CHECK (favorite IN (0, 1)),
  notes TEXT,
  added_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  last_activity_at INTEGER,
  PRIMARY KEY (tenant_id, title_id)
) STRICT;

INSERT INTO library_new
  (tenant_id, title_id, status, rating, favorite, notes, added_at, updated_at, last_activity_at)
SELECT 1, title_id, status, rating, favorite, notes, added_at, updated_at, last_activity_at
FROM library;

DROP TABLE library;

ALTER TABLE library_new RENAME TO library;

CREATE INDEX idx_library_status ON library(tenant_id, status, updated_at DESC);
CREATE INDEX idx_library_updated ON library(tenant_id, updated_at DESC);

CREATE TABLE playback_state_new (
  tenant_id INTEGER NOT NULL DEFAULT 1 REFERENCES tenants(id),
  title_id INTEGER NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
  episode_id INTEGER NOT NULL DEFAULT 0,
  position_sec INTEGER NOT NULL DEFAULT 0 CHECK (position_sec >= 0),
  duration_sec INTEGER NOT NULL DEFAULT 0 CHECK (duration_sec >= 0),
  completed INTEGER NOT NULL DEFAULT 0 CHECK (completed IN (0, 1)),
  origin TEXT NOT NULL CHECK (origin IN ('player', 'manual', 'smtc', 'trakt', 'anilist', 'jellyfin', 'plex', 'import')),
  updated_at INTEGER NOT NULL,
  PRIMARY KEY (tenant_id, title_id, episode_id)
) STRICT;

INSERT INTO playback_state_new
  (tenant_id, title_id, episode_id, position_sec, duration_sec, completed, origin, updated_at)
SELECT 1, title_id, episode_id, position_sec, duration_sec, completed, origin, updated_at
FROM playback_state;

DROP TABLE playback_state;

ALTER TABLE playback_state_new RENAME TO playback_state;

CREATE INDEX idx_playback_updated ON playback_state(tenant_id, updated_at DESC);

-- History keeps its integer row id, which is the rowid alias inserts rely on.
-- Every lookup index starts with the tenant key instead.
CREATE TABLE history_new (
  id INTEGER PRIMARY KEY,
  tenant_id INTEGER NOT NULL DEFAULT 1 REFERENCES tenants(id),
  title_id INTEGER NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
  episode_id INTEGER NOT NULL DEFAULT 0,
  watched_at INTEGER NOT NULL,
  position_sec INTEGER NOT NULL DEFAULT 0,
  duration_sec INTEGER NOT NULL DEFAULT 0,
  completed INTEGER NOT NULL DEFAULT 0 CHECK (completed IN (0, 1)),
  origin TEXT NOT NULL,
  source_id TEXT,
  deleted_at INTEGER
) STRICT;

INSERT INTO history_new
  (id, tenant_id, title_id, episode_id, watched_at, position_sec, duration_sec, completed,
   origin, source_id, deleted_at)
SELECT id, 1, title_id, episode_id, watched_at, position_sec, duration_sec, completed,
       origin, source_id, deleted_at
FROM history;

DROP TABLE history;

ALTER TABLE history_new RENAME TO history;

CREATE INDEX idx_history_watched ON history(tenant_id, watched_at DESC);
CREATE INDEX idx_history_title ON history(tenant_id, title_id, watched_at DESC);

-- Media servers keep the server id as a globally unique TEXT key because the
-- secret store is still keyed by it. The tenant is the first primary key part
-- and the child caches are rebuilt with it.
CREATE TEMP TABLE media_items_backup AS SELECT * FROM media_items;
CREATE TEMP TABLE media_playback_backup AS SELECT * FROM media_playback;

CREATE TABLE media_servers_new (
  tenant_id INTEGER NOT NULL DEFAULT 1 REFERENCES tenants(id),
  id TEXT NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('jellyfin', 'plex')),
  name TEXT NOT NULL,
  base_url TEXT NOT NULL,
  user_id TEXT NOT NULL,
  user_name TEXT,
  server_version TEXT,
  movie_libraries INTEGER,
  show_libraries INTEGER,
  created_at INTEGER NOT NULL,
  last_seen_at INTEGER,
  PRIMARY KEY (tenant_id, id),
  UNIQUE (id)
) STRICT;

INSERT INTO media_servers_new
  (tenant_id, id, kind, name, base_url, user_id, user_name, server_version,
   movie_libraries, show_libraries, created_at, last_seen_at)
SELECT 1, id, kind, name, base_url, user_id, user_name, server_version,
       movie_libraries, show_libraries, created_at, last_seen_at
FROM media_servers;

DROP TABLE media_servers;

ALTER TABLE media_servers_new RENAME TO media_servers;

CREATE INDEX idx_media_servers_kind ON media_servers(tenant_id, kind);

INSERT INTO media_items
  (id, server_id, item_id, kind, title, year, overview, poster_url,
   backdrop_url, runtime_sec, parent_id, series_id, season_number,
   episode_number, played_percent, last_synced_at, library_type)
SELECT id, server_id, item_id, kind, title, year, overview, poster_url,
       backdrop_url, runtime_sec, parent_id, series_id, season_number,
       episode_number, played_percent, last_synced_at, library_type
FROM media_items_backup;

CREATE TABLE media_playback_new (
  tenant_id INTEGER NOT NULL DEFAULT 1 REFERENCES tenants(id),
  server_id TEXT NOT NULL REFERENCES media_servers(id) ON DELETE CASCADE,
  item_id TEXT NOT NULL,
  position_sec INTEGER NOT NULL DEFAULT 0 CHECK (position_sec >= 0),
  duration_sec INTEGER NOT NULL DEFAULT 0 CHECK (duration_sec >= 0),
  played INTEGER NOT NULL DEFAULT 0 CHECK (played IN (0, 1)),
  play_session_id TEXT,
  updated_at INTEGER NOT NULL,
  PRIMARY KEY (tenant_id, server_id, item_id)
) STRICT;

INSERT INTO media_playback_new
  (tenant_id, server_id, item_id, position_sec, duration_sec, played, play_session_id,
   updated_at)
SELECT 1, server_id, item_id, position_sec, duration_sec, played, play_session_id,
       updated_at
FROM media_playback_backup;

DROP TABLE media_playback;

ALTER TABLE media_playback_new RENAME TO media_playback;

CREATE INDEX idx_media_playback_updated ON media_playback(tenant_id, updated_at DESC);

DROP TABLE media_items_backup;
DROP TABLE media_playback_backup;

-- Extensions are installed per tenant. The package id stays globally unique so
-- the existing foreign keys and lookups keep one row per package.
CREATE TEMP TABLE extension_storage_backup AS SELECT * FROM extension_storage;
CREATE TEMP TABLE extension_logs_backup AS SELECT * FROM extension_logs;

CREATE TABLE extensions_new (
  tenant_id INTEGER NOT NULL DEFAULT 1 REFERENCES tenants(id),
  id TEXT NOT NULL,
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
  last_health_message TEXT,
  PRIMARY KEY (tenant_id, id),
  UNIQUE (id)
) STRICT;

INSERT INTO extensions_new
  (tenant_id, id, name, version, api_version, kind, manifest_json, code, code_sha256,
   trust, enabled, storage_kb, installed_at, updated_at, last_error, last_health_at,
   last_health_ok, last_health_message)
SELECT 1, id, name, version, api_version, kind, manifest_json, code, code_sha256,
       trust, enabled, storage_kb, installed_at, updated_at, last_error, last_health_at,
       last_health_ok, last_health_message
FROM extensions;

DROP TABLE extensions;

ALTER TABLE extensions_new RENAME TO extensions;

INSERT INTO extension_logs
  (id, extension_id, level, message, context_json, created_at)
SELECT id, extension_id, level, message, context_json, created_at
FROM extension_logs_backup;

CREATE TABLE extension_storage_new (
  tenant_id INTEGER NOT NULL DEFAULT 1 REFERENCES tenants(id),
  extension_id TEXT NOT NULL REFERENCES extensions(id) ON DELETE CASCADE,
  key TEXT NOT NULL,
  value BLOB NOT NULL,
  value_bytes INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  PRIMARY KEY (tenant_id, extension_id, key)
) STRICT;

INSERT INTO extension_storage_new
  (tenant_id, extension_id, key, value, value_bytes, updated_at)
SELECT 1, extension_id, key, value, value_bytes, updated_at
FROM extension_storage_backup;

DROP TABLE extension_storage;

ALTER TABLE extension_storage_new RENAME TO extension_storage;

DROP TABLE extension_storage_backup;
DROP TABLE extension_logs_backup;

-- Stremio addons are installed per tenant. The manifest URL is unique within a
-- tenant, not across the whole install.
CREATE TEMP TABLE stremio_addon_logs_backup AS SELECT * FROM stremio_addon_logs;

CREATE TABLE stremio_addons_new (
  tenant_id INTEGER NOT NULL DEFAULT 1 REFERENCES tenants(id),
  id TEXT NOT NULL,
  manifest_url TEXT NOT NULL,
  name TEXT NOT NULL,
  version TEXT NOT NULL,
  manifest_json TEXT NOT NULL,
  resources_json TEXT NOT NULL,
  types_json TEXT NOT NULL,
  prefixes_json TEXT NOT NULL,
  enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
  installed_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  PRIMARY KEY (tenant_id, id),
  UNIQUE (id),
  UNIQUE (tenant_id, manifest_url)
) STRICT;

INSERT INTO stremio_addons_new
  (tenant_id, id, manifest_url, name, version, manifest_json, resources_json,
   types_json, prefixes_json, enabled, installed_at, updated_at)
SELECT 1, id, manifest_url, name, version, manifest_json, resources_json,
       types_json, prefixes_json, enabled, installed_at, updated_at
FROM stremio_addons;

DROP TABLE stremio_addons;

ALTER TABLE stremio_addons_new RENAME TO stremio_addons;

INSERT INTO stremio_addon_logs
  (id, addon_id, level, message, created_at)
SELECT id, addon_id, level, message, created_at
FROM stremio_addon_logs_backup;

DROP TABLE stremio_addon_logs_backup;
