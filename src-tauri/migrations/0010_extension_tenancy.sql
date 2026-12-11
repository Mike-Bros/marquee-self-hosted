-- Extensions become tenant-owned by package id. 0009 kept UNIQUE (id) so the
-- old child foreign keys kept working, but that also stopped two tenants from
-- owning the same package. This migration drops the global uniqueness, moves
-- the child tables to composite tenant foreign keys and seeds a built-in row
-- per tenant.
--
-- SQLite cannot alter a foreign key in place, so both child tables are backed
-- up and rebuilt. Foreign keys stay on: dropping the old extensions table
-- cascades the old child rows away, and the backups are the only source for
-- the rebuilt rows.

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
  PRIMARY KEY (tenant_id, id)
) STRICT;

INSERT INTO extensions_new
  (tenant_id, id, name, version, api_version, kind, manifest_json, code, code_sha256,
   trust, enabled, storage_kb, installed_at, updated_at, last_error, last_health_at,
   last_health_ok, last_health_message)
SELECT tenant_id, id, name, version, api_version, kind, manifest_json, code, code_sha256,
       trust, enabled, storage_kb, installed_at, updated_at, last_error, last_health_at,
       last_health_ok, last_health_message
FROM extensions;

DROP TABLE extensions;

ALTER TABLE extensions_new RENAME TO extensions;

-- Storage follows the owning extension row. The backup tenant column is not
-- trusted here: the extension row is the authority for the tenant.
CREATE TABLE extension_storage_new (
  tenant_id INTEGER NOT NULL DEFAULT 1 REFERENCES tenants(id),
  extension_id TEXT NOT NULL,
  key TEXT NOT NULL,
  value BLOB NOT NULL,
  value_bytes INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  PRIMARY KEY (tenant_id, extension_id, key),
  FOREIGN KEY (tenant_id, extension_id) REFERENCES extensions(tenant_id, id) ON DELETE CASCADE
) STRICT;

INSERT INTO extension_storage_new
  (tenant_id, extension_id, key, value, value_bytes, updated_at)
SELECT e.tenant_id, s.extension_id, s.key, s.value, s.value_bytes, s.updated_at
FROM extension_storage_backup s
JOIN extensions e ON e.id = s.extension_id;

DROP TABLE extension_storage;

ALTER TABLE extension_storage_new RENAME TO extension_storage;

-- Logs gain the tenant column and the same composite owner. Rows whose
-- extension no longer exists cannot satisfy the new foreign key and are not
-- carried over.
CREATE TABLE extension_logs_new (
  id INTEGER PRIMARY KEY,
  tenant_id INTEGER NOT NULL DEFAULT 1 REFERENCES tenants(id),
  extension_id TEXT NOT NULL,
  level TEXT NOT NULL CHECK (level IN ('info','warn','error')),
  message TEXT NOT NULL,
  context_json TEXT,
  created_at INTEGER NOT NULL,
  FOREIGN KEY (tenant_id, extension_id) REFERENCES extensions(tenant_id, id) ON DELETE CASCADE
) STRICT;

INSERT INTO extension_logs_new
  (id, tenant_id, extension_id, level, message, context_json, created_at)
SELECT l.id, e.tenant_id, l.extension_id, l.level, l.message, l.context_json, l.created_at
FROM extension_logs_backup l
JOIN extensions e ON e.id = l.extension_id;

DROP TABLE extension_logs;

ALTER TABLE extension_logs_new RENAME TO extension_logs;

CREATE INDEX idx_ext_logs ON extension_logs(tenant_id, extension_id, created_at DESC);

DROP TABLE extension_storage_backup;
DROP TABLE extension_logs_backup;

-- One built-in row per tenant. The canonical built-in set is every package id
-- stored with trust 'builtin': the compiled-in packages are installed with
-- that trust and no other install path can claim it. A tenant that already
-- owns a package id keeps its row and enabled flag. A seeded row starts
-- enabled with no recorded error or health result.
INSERT INTO extensions
  (tenant_id, id, name, version, api_version, kind, manifest_json, code, code_sha256,
   trust, enabled, storage_kb, installed_at, updated_at, last_error, last_health_at,
   last_health_ok, last_health_message)
SELECT t.id, src.id, src.name, src.version, src.api_version, src.kind, src.manifest_json,
       src.code, src.code_sha256, 'builtin', 1, src.storage_kb, src.installed_at,
       src.updated_at, NULL, NULL, NULL, NULL
FROM tenants t
JOIN (
  SELECT id, MIN(tenant_id) AS source_tenant
  FROM extensions
  WHERE trust = 'builtin'
  GROUP BY id
) ids
JOIN extensions src ON src.tenant_id = ids.source_tenant AND src.id = ids.id
WHERE NOT EXISTS (
  SELECT 1 FROM extensions e WHERE e.tenant_id = t.id AND e.id = src.id
);
