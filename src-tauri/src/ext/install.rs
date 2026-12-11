use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::db::extensions::ExtensionRow;
use crate::error::{AppError, AppResult};
use crate::ext::manifest::Manifest;
use crate::ext::package::{parse_package, ExtPackage};

pub const PENDING_TTL_SECS: u64 = 300;
const MAX_PENDING_PER_SUBJECT: usize = 8;
const MAX_SUBJECT_BYTES: usize = 256;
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

/// Inspected packages wait here for a consent click. Each entry is keyed by
/// the verified subject that uploaded it and by its one-time token, so a token
/// issued to one subject cannot be consumed by another. The entry expires
/// after five minutes and install re-parses the stored bytes, so nothing on a
/// disk can change what the user reviewed. Bytes and manifest stay in memory.
pub struct PendingStore {
    entries: Mutex<HashMap<(String, String), PendingPackage>>,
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
        subject: &str,
        bytes: Vec<u8>,
        manifest: Manifest,
        code_sha256: String,
    ) -> AppResult<String> {
        if subject.trim().is_empty()
            || subject.len() > MAX_SUBJECT_BYTES
            || subject.chars().any(char::is_control)
        {
            return Err(AppError::unauthorized());
        }
        let now = Instant::now();
        let token = random_token()?;
        let mut entries = self
            .entries
            .lock()
            .map_err(|_| AppError::internal("The package inspection store is unavailable."))?;
        entries.retain(|_, pending| pending.expires_at > now);
        let mut owned: Vec<((String, String), Instant)> = entries
            .iter()
            .filter(|((owner, _), _)| owner == subject)
            .map(|(key, pending)| (key.clone(), pending.expires_at))
            .collect();
        while owned.len() >= MAX_PENDING_PER_SUBJECT {
            owned.sort_by_key(|(_, expires_at)| *expires_at);
            let (oldest, _) = owned.remove(0);
            entries.remove(&oldest);
        }
        entries.insert(
            (subject.to_string(), token.clone()),
            PendingPackage {
                bytes,
                manifest,
                code_sha256,
                expires_at: now + self.ttl,
            },
        );
        Ok(token)
    }

    /// Consume one token for the subject it was issued to. A token presented
    /// by another subject answers as expired and stays usable by its owner.
    pub fn take(&self, subject: &str, token: &str) -> AppResult<PendingPackage> {
        if token.is_empty() || token.len() > MAX_TOKEN_BYTES {
            return Err(AppError::extension_pending_expired());
        }
        let mut entries = self
            .entries
            .lock()
            .map_err(|_| AppError::internal("The package inspection store is unavailable."))?;
        let key = (subject.to_string(), token.to_string());
        let Some(pending) = entries.remove(&key) else {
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

/// Parse uploaded package bytes with the same in-memory reader the desktop
/// core uses. No file is opened, no path is accepted and nothing is extracted
/// to disk.
pub fn parse_upload(bytes: &[u8]) -> AppResult<ExtPackage> {
    parse_package(bytes).map_err(|error| AppError::extension_package_invalid(error.message))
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
    fn pending_tokens_are_subject_bound_one_time_and_expire() {
        let store = PendingStore::with_ttl(Duration::from_secs(60));
        let manifest = valid_manifest();
        let token = store
            .insert("alice", b"bytes".to_vec(), manifest, "hash".to_string())
            .expect("insert");
        assert_eq!(store.len(), 1);
        assert_eq!(
            store
                .take("bob", &token)
                .expect_err("cross subject")
                .code
                .as_str(),
            "EXT_PENDING_EXPIRED"
        );
        assert_eq!(
            store.len(),
            1,
            "a refused subject must not consume the token"
        );
        let pending = store.take("alice", &token).expect("take");
        assert_eq!(pending.code_sha256, "hash");
        assert_eq!(
            store
                .take("alice", &token)
                .expect_err("reuse")
                .code
                .as_str(),
            "EXT_PENDING_EXPIRED"
        );

        let expired = PendingStore::with_ttl(Duration::ZERO);
        let token = expired
            .insert(
                "alice",
                b"bytes".to_vec(),
                valid_manifest(),
                "hash".to_string(),
            )
            .expect("insert");
        assert_eq!(
            expired
                .take("alice", &token)
                .expect_err("expired")
                .code
                .as_str(),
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
