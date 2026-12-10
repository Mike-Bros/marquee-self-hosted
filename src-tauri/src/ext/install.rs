use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::db::extensions::ExtensionRow;
use crate::error::{AppError, AppResult};
use crate::ext::manifest::Manifest;
use crate::ext::package::{parse_package, ExtPackage, MAX_ARCHIVE_BYTES};

pub const PENDING_TTL_SECS: u64 = 300;
const MAX_PENDING: usize = 8;
const MAX_PATH_BYTES: usize = 4096;
const MAX_TOKEN_BYTES: usize = 128;

/// What the permission sheet shows. The token is one-time and lives only in
/// memory; the raw path never crosses back to the page.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionInspect {
    pub token: String,
    pub id: String,
    pub name: String,
    pub version: String,
    pub api_version: String,
    pub description: String,
    pub capabilities: Vec<String>,
    pub legal_kind: String,
    pub network: bool,
    pub network_hosts: Vec<String>,
    pub media_origins: Vec<String>,
    pub storage_kb: u32,
    pub code_bytes: usize,
    pub archive_bytes: usize,
    pub code_sha256: String,
    pub icon_present: bool,
    pub trust: String,
    pub existing_id: Option<String>,
    pub existing_trust: Option<String>,
    pub update: Option<ExtensionUpdateDiff>,
}

/// An update diff calls out anything that widens the package. Storage is kept
/// on a same-id update, so the user only has to review the changed surface.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionUpdateDiff {
    pub previous_version: String,
    pub next_version: String,
    pub code_changed: bool,
    pub name_changed: bool,
    pub description_changed: bool,
    pub capabilities_added: Vec<String>,
    pub capabilities_removed: Vec<String>,
    pub hosts_added: Vec<String>,
    pub hosts_removed: Vec<String>,
    pub origins_added: Vec<String>,
    pub origins_removed: Vec<String>,
    pub network_before: bool,
    pub network_after: bool,
    pub storage_kb_before: u32,
    pub storage_kb_after: u32,
    pub legal_kind_before: String,
    pub legal_kind_after: String,
    pub permission_widened: bool,
}

#[derive(Debug)]
pub struct PendingPackage {
    pub bytes: Vec<u8>,
    pub manifest: Manifest,
    pub code_sha256: String,
    expires_at: Instant,
}

/// Inspected packages wait here for a consent click. The entry expires after
/// five minutes and install re-parses the stored bytes, so a swapped file on
/// disk cannot change what the user reviewed.
pub struct PendingStore {
    entries: Mutex<HashMap<String, PendingPackage>>,
    ttl: Duration,
}

impl Default for PendingStore {
    fn default() -> Self {
        Self::with_ttl(Duration::from_secs(PENDING_TTL_SECS))
    }
}

impl PendingStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_ttl(ttl: Duration) -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
            ttl,
        }
    }

    pub fn insert(
        &self,
        bytes: Vec<u8>,
        manifest: Manifest,
        code_sha256: String,
    ) -> AppResult<String> {
        let now = Instant::now();
        let token = random_token()?;
        let mut entries = self
            .entries
            .lock()
            .map_err(|_| AppError::internal("The package inspection store is unavailable."))?;
        entries.retain(|_, pending| pending.expires_at > now);
        while entries.len() >= MAX_PENDING {
            let oldest = entries
                .iter()
                .min_by_key(|(_, pending)| pending.expires_at)
                .map(|(token, _)| token.clone());
            match oldest {
                Some(token) => {
                    entries.remove(&token);
                }
                None => break,
            }
        }
        entries.insert(
            token.clone(),
            PendingPackage {
                bytes,
                manifest,
                code_sha256,
                expires_at: now + self.ttl,
            },
        );
        Ok(token)
    }

    pub fn take(&self, token: &str) -> AppResult<PendingPackage> {
        if token.is_empty() || token.len() > MAX_TOKEN_BYTES {
            return Err(AppError::extension_pending_expired());
        }
        let mut entries = self
            .entries
            .lock()
            .map_err(|_| AppError::internal("The package inspection store is unavailable."))?;
        let Some(pending) = entries.remove(token) else {
            return Err(AppError::extension_pending_expired());
        };
        if Instant::now() >= pending.expires_at {
            return Err(AppError::extension_pending_expired());
        }
        Ok(pending)
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.entries
            .lock()
            .map(|entries| entries.len())
            .unwrap_or(0)
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Read one `.mqx` file with the archive cap applied while reading. No path is
/// returned in an error and nothing is written to disk.
pub fn read_and_parse(path: &str) -> AppResult<(Vec<u8>, ExtPackage)> {
    if path.is_empty() || path.len() > MAX_PATH_BYTES {
        return Err(AppError::validation("Choose a .mqx package file."));
    }
    let extension = Path::new(path)
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default();
    if !extension.eq_ignore_ascii_case("mqx") {
        return Err(AppError::extension_package_invalid(
            "The package must be a .mqx file.",
        ));
    }
    let file = File::open(path).map_err(|_| {
        AppError::extension_package_invalid("The package file could not be opened.")
    })?;
    let mut bytes = Vec::new();
    file.take(MAX_ARCHIVE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| AppError::extension_package_invalid("The package file could not be read."))?;
    let package = parse_package(&bytes)
        .map_err(|error| AppError::extension_package_invalid(error.message))?;
    Ok((bytes, package))
}

pub fn build_inspect(
    token: String,
    bytes: &[u8],
    package: &ExtPackage,
    existing: Option<&ExtensionRow>,
) -> AppResult<ExtensionInspect> {
    let update = match existing {
        Some(row) => Some(update_diff(row, package)?),
        None => None,
    };
    Ok(ExtensionInspect {
        token,
        id: package.manifest.id.clone(),
        name: package.manifest.name.clone(),
        version: package.manifest.version.clone(),
        api_version: package.manifest.api_version.clone(),
        description: package.manifest.metadata.description.clone(),
        capabilities: package
            .manifest
            .capabilities()
            .into_iter()
            .map(str::to_string)
            .collect(),
        legal_kind: package.manifest.legal.kind.as_str().to_string(),
        network: package.manifest.permissions.network,
        network_hosts: network_hosts(&package.manifest),
        media_origins: package.manifest.permissions.media_origins.clone(),
        storage_kb: package.manifest.permissions.storage_kb,
        code_bytes: package.code.len(),
        archive_bytes: bytes.len(),
        code_sha256: package.code_sha256(),
        icon_present: package.icon_present,
        trust: "community".to_string(),
        existing_id: existing.map(|row| row.id.clone()),
        existing_trust: existing.map(|row| row.trust.clone()),
        update,
    })
}

pub fn network_hosts(manifest: &Manifest) -> Vec<String> {
    manifest
        .permissions
        .media_origins
        .iter()
        .map(|origin| {
            origin
                .strip_prefix("https://")
                .unwrap_or(origin)
                .split('/')
                .next()
                .unwrap_or(origin)
                .to_string()
        })
        .collect()
}

fn update_diff(row: &ExtensionRow, package: &ExtPackage) -> AppResult<ExtensionUpdateDiff> {
    let previous = row.manifest().map_err(|_| {
        AppError::extension_package_invalid(
            "The installed package manifest could not be read. Remove it before installing this file.",
        )
    })?;
    let previous_capabilities: Vec<String> = previous
        .capabilities()
        .into_iter()
        .map(str::to_string)
        .collect();
    let next_capabilities: Vec<String> = package
        .manifest
        .capabilities()
        .into_iter()
        .map(str::to_string)
        .collect();
    let previous_hosts = network_hosts(&previous);
    let next_hosts = network_hosts(&package.manifest);
    let origins_added = added(
        &previous.permissions.media_origins,
        &package.manifest.permissions.media_origins,
    );
    let origins_removed = added(
        &package.manifest.permissions.media_origins,
        &previous.permissions.media_origins,
    );
    let capabilities_added = added(&previous_capabilities, &next_capabilities);
    let capabilities_removed = added(&next_capabilities, &previous_capabilities);
    let hosts_added = added(&previous_hosts, &next_hosts);
    let hosts_removed = added(&next_hosts, &previous_hosts);
    let network_before = previous.permissions.network;
    let network_after = package.manifest.permissions.network;
    let storage_kb_before = previous.permissions.storage_kb;
    let storage_kb_after = package.manifest.permissions.storage_kb;
    let permission_widened = !capabilities_added.is_empty()
        || !origins_added.is_empty()
        || (!network_before && network_after)
        || storage_kb_after > storage_kb_before;

    Ok(ExtensionUpdateDiff {
        previous_version: previous.version.clone(),
        next_version: package.manifest.version.clone(),
        code_changed: row.code_sha256 != package.code_sha256(),
        name_changed: previous.name != package.manifest.name,
        description_changed: previous.metadata.description != package.manifest.metadata.description,
        capabilities_added,
        capabilities_removed,
        hosts_added,
        hosts_removed,
        origins_added,
        origins_removed,
        network_before,
        network_after,
        storage_kb_before,
        storage_kb_after,
        legal_kind_before: previous.legal.kind.as_str().to_string(),
        legal_kind_after: package.manifest.legal.kind.as_str().to_string(),
        permission_widened,
    })
}

fn added(previous: &[String], next: &[String]) -> Vec<String> {
    next.iter()
        .filter(|value| !previous.iter().any(|entry| entry == *value))
        .cloned()
        .collect()
}

fn random_token() -> AppResult<String> {
    let mut bytes = [0u8; 32];
    getrandom::getrandom(&mut bytes)
        .map_err(|_| AppError::internal("A secure inspection token could not be generated."))?;
    Ok(hex::encode(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ext::manifest::valid_manifest;

    #[test]
    fn network_hosts_keep_wildcards_and_drop_paths() {
        let mut manifest = valid_manifest();
        manifest.permissions.media_origins = vec![
            "https://archive.org".to_string(),
            "https://*.archive.org".to_string(),
            "https://media.w3.org/2010/*".to_string(),
        ];
        assert_eq!(
            network_hosts(&manifest),
            vec!["archive.org", "*.archive.org", "media.w3.org"]
        );
    }

    #[test]
    fn pending_tokens_are_one_time_and_expire() {
        let store = PendingStore::with_ttl(Duration::from_secs(60));
        let manifest = valid_manifest();
        let token = store
            .insert(b"bytes".to_vec(), manifest, "hash".to_string())
            .expect("insert");
        assert_eq!(store.len(), 1);
        let pending = store.take(&token).expect("take");
        assert_eq!(pending.code_sha256, "hash");
        assert_eq!(
            store.take(&token).expect_err("reuse").code.as_str(),
            "EXT_PENDING_EXPIRED"
        );

        let expired = PendingStore::with_ttl(Duration::ZERO);
        let token = expired
            .insert(b"bytes".to_vec(), valid_manifest(), "hash".to_string())
            .expect("insert");
        assert_eq!(
            expired.take(&token).expect_err("expired").code.as_str(),
            "EXT_PENDING_EXPIRED"
        );
    }

    #[test]
    fn a_path_scoped_origin_change_widens_permissions() {
        let mut previous = valid_manifest();
        previous.permissions.media_origins = vec!["https://example.com/api/*".to_string()];
        let row = ExtensionRow {
            id: previous.id.clone(),
            name: previous.name.clone(),
            version: previous.version.clone(),
            api_version: previous.api_version.clone(),
            manifest_json: previous.to_json().expect("manifest json"),
            code: b"old".to_vec(),
            code_sha256: "old-hash".to_string(),
            trust: "community".to_string(),
            enabled: true,
            storage_kb: previous.permissions.storage_kb,
            installed_at: 1,
            updated_at: 2,
            last_error: None,
            last_health_at: None,
            last_health_ok: None,
            last_health_message: None,
        };
        let mut next = valid_manifest();
        next.permissions.media_origins = vec![
            "https://example.com/api/*".to_string(),
            "https://example.com/private/*".to_string(),
        ];
        let package = ExtPackage {
            manifest: next,
            code: "globalThis.marquee = {};".to_string(),
            icon_present: false,
        };
        let diff = update_diff(&row, &package).expect("diff");
        assert!(diff.hosts_added.is_empty());
        assert_eq!(
            diff.origins_added,
            vec!["https://example.com/private/*".to_string()]
        );
        assert!(diff.permission_widened);
    }
}
