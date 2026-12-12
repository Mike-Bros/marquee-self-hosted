-- Stremio addons become tenant-owned by addon id. 0009 kept UNIQUE (id) so
-- the log foreign key kept working, but that also stopped two tenants from
-- owning the same addon. This migration drops the global uniqueness and
-- moves the log table to a composite tenant foreign key, the same shape
-- 0010 gave extension logs.
--
-- SQLite cannot alter a foreign key in place, so the log rows are backed up
-- and rebuilt against the owning addon row. Foreign keys stay on: dropping
-- the old addons table cascades the old log rows away, and the backup is the
-- only source for the rebuilt rows.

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
  UNIQUE (tenant_id, manifest_url)
) STRICT;

INSERT INTO stremio_addons_new
  (tenant_id, id, manifest_url, name, version, manifest_json, resources_json,
   types_json, prefixes_json, enabled, installed_at, updated_at)
SELECT tenant_id, id, manifest_url, name, version, manifest_json, resources_json,
       types_json, prefixes_json, enabled, installed_at, updated_at
FROM stremio_addons;

DROP TABLE stremio_addons;

ALTER TABLE stremio_addons_new RENAME TO stremio_addons;

CREATE TABLE stremio_addon_logs_new (
  id INTEGER PRIMARY KEY,
  tenant_id INTEGER NOT NULL REFERENCES tenants(id),
  addon_id TEXT NOT NULL,
  level TEXT NOT NULL CHECK (level IN ('info', 'warn', 'error')),
  message TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  FOREIGN KEY (tenant_id, addon_id) REFERENCES stremio_addons(tenant_id, id) ON DELETE CASCADE
) STRICT;

INSERT INTO stremio_addon_logs_new
  (id, tenant_id, addon_id, level, message, created_at)
SELECT l.id, a.tenant_id, l.addon_id, l.level, l.message, l.created_at
FROM stremio_addon_logs_backup l
JOIN stremio_addons a ON a.id = l.addon_id;

DROP TABLE stremio_addon_logs;

ALTER TABLE stremio_addon_logs_new RENAME TO stremio_addon_logs;

CREATE INDEX idx_stremio_addon_logs ON stremio_addon_logs(tenant_id, addon_id, created_at DESC);

DROP TABLE stremio_addon_logs_backup;
