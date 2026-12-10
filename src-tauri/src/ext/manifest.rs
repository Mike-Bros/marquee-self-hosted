use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::ext::net::{public_https_url, HostRule};

const MAX_ID_BYTES: usize = 128;
const MAX_NAME_BYTES: usize = 80;
const MAX_DESCRIPTION_BYTES: usize = 500;
const MAX_ATTRIBUTION_BYTES: usize = 500;
const MAX_MEDIA_ORIGINS: usize = 16;
const MAX_REGIONS: usize = 40;
const MAX_STORAGE_KB: u32 = 1024;

/// Allowed source monetization is deliberately absent: an extension cannot
/// declare DRM, a paid service, or an unknown legal basis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LegalKind {
    PublicDomain,
    CreativeCommons,
    UserLibrary,
    OfficialFree,
    LocalFiles,
    ThirdPartyExplicit,
}

impl LegalKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PublicDomain => "public-domain",
            Self::CreativeCommons => "creative-commons",
            Self::UserLibrary => "user-library",
            Self::OfficialFree => "official-free",
            Self::LocalFiles => "local-files",
            Self::ThirdPartyExplicit => "third-party-explicit",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Capability {
    Catalog,
    Metadata,
    Availability,
    Stream,
    Pstream,
}

impl Capability {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Catalog => "catalog",
            Self::Metadata => "metadata",
            Self::Availability => "availability",
            Self::Stream => "stream",
            Self::Pstream => "pstream",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StreamKind {
    Mp4,
    Hls,
}

impl StreamKind {
    #[cfg(test)]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mp4 => "mp4",
            Self::Hls => "hls",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtensionOp {
    HealthCheck,
    CatalogList,
    CatalogSearch,
    MetadataGet,
    AvailabilityList,
    StreamResolve,
    PstreamResolve,
    PstreamEmbed,
}

impl ExtensionOp {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "health.check" => Some(Self::HealthCheck),
            "catalog.list" => Some(Self::CatalogList),
            "catalog.search" => Some(Self::CatalogSearch),
            "metadata.get" => Some(Self::MetadataGet),
            "availability.list" => Some(Self::AvailabilityList),
            "stream.resolve" => Some(Self::StreamResolve),
            "pstream.resolve" => Some(Self::PstreamResolve),
            "pstream.embed" => Some(Self::PstreamEmbed),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::HealthCheck => "health.check",
            Self::CatalogList => "catalog.list",
            Self::CatalogSearch => "catalog.search",
            Self::MetadataGet => "metadata.get",
            Self::AvailabilityList => "availability.list",
            Self::StreamResolve => "stream.resolve",
            Self::PstreamResolve => "pstream.resolve",
            Self::PstreamEmbed => "pstream.embed",
        }
    }

    pub fn required_capability(self) -> Option<Capability> {
        match self {
            Self::HealthCheck => None,
            Self::CatalogList | Self::CatalogSearch => Some(Capability::Catalog),
            Self::MetadataGet => Some(Capability::Metadata),
            Self::AvailabilityList => Some(Capability::Availability),
            Self::StreamResolve => Some(Capability::Stream),
            Self::PstreamResolve | Self::PstreamEmbed => Some(Capability::Pstream),
        }
    }

    pub fn is_resolve(self) -> bool {
        matches!(
            self,
            Self::StreamResolve | Self::PstreamResolve | Self::PstreamEmbed
        )
    }
}

/// The operations a package must define for its declared capabilities to count
/// as healthy. `pstream.embed` is deliberately absent: it is an optional second
/// stage, so a package that only finds embeds still passes health and stays
/// usable through the browser handoff.
pub fn ops_for_capability(capability: Capability) -> &'static [&'static str] {
    match capability {
        Capability::Catalog => &["catalog.list", "catalog.search"],
        Capability::Metadata => &["metadata.get"],
        Capability::Availability => &["availability.list"],
        Capability::Stream => &["stream.resolve"],
        Capability::Pstream => &["pstream.resolve"],
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AetherMeta {
    #[serde(default)]
    pub four_k: bool,
    #[serde(default)]
    pub dual_audio: bool,
    #[serde(default)]
    pub subtitles: bool,
    #[serde(default)]
    pub ads: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub api_version: String,
    pub kind: String,
    pub entry: String,
    pub capabilities: Vec<Capability>,
    pub metadata: ManifestMetadata,
    pub availability: AvailabilitySpec,
    pub stream: StreamSpec,
    pub legal: LegalSpec,
    pub permissions: Permissions,
    #[serde(default)]
    pub aether: Option<AetherMeta>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ManifestMetadata {
    pub description: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub homepage: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AvailabilitySpec {
    #[serde(default)]
    pub regions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StreamSpec {
    pub kinds: Vec<StreamKind>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LegalSpec {
    pub kind: LegalKind,
    #[serde(default)]
    pub attribution: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Permissions {
    pub network: bool,
    pub media_origins: Vec<String>,
    pub storage_kb: u32,
}

impl Manifest {
    pub fn validate(&self) -> AppResult<()> {
        if self.id.len() < 3 || self.id.len() > MAX_ID_BYTES {
            return Err(invalid("id must be 3 to 128 characters"));
        }
        if !self.id.contains('.') {
            return Err(invalid("id must be a reverse-DNS name"));
        }
        if !self
            .id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-' | '_'))
        {
            return Err(invalid(
                "id may contain lowercase letters, digits, dots, dashes and underscores only",
            ));
        }
        if self.id.starts_with(|c: char| !c.is_ascii_lowercase()) {
            return Err(invalid("id must start with a lowercase letter"));
        }
        if self.id.contains("..") {
            return Err(invalid("id cannot contain consecutive dots"));
        }
        let name = self.name.trim();
        if name.is_empty() || name.len() > MAX_NAME_BYTES {
            return Err(invalid("name must be 1 to 80 characters"));
        }
        validate_version(&self.version)?;
        if self.api_version != "1.0" && self.api_version != "1.1" {
            return Err(invalid("apiVersion must be 1.0 or 1.1"));
        }
        if self.capabilities.contains(&Capability::Pstream) && self.api_version != "1.1" {
            return Err(invalid("pstream needs apiVersion 1.1"));
        }
        if self.kind != "provider" {
            return Err(invalid("kind must be provider"));
        }
        if self.entry != "index.js" {
            return Err(invalid("entry must be index.js in .mqx v1"));
        }
        if self.capabilities.is_empty() {
            return Err(invalid("capabilities needs at least one entry"));
        }
        let mut seen = Vec::new();
        for capability in &self.capabilities {
            if seen.contains(capability) {
                return Err(invalid("capabilities contains a duplicate"));
            }
            seen.push(*capability);
        }
        let description = self.metadata.description.trim();
        if description.is_empty() || description.len() > MAX_DESCRIPTION_BYTES {
            return Err(invalid("metadata.description must be 1 to 500 characters"));
        }
        if let Some(icon) = &self.metadata.icon {
            if !safe_file_name(icon) {
                return Err(invalid("metadata.icon must be a relative file name"));
            }
        }
        if let Some(homepage) = &self.metadata.homepage {
            if public_https_url(homepage).is_none() {
                return Err(invalid("metadata.homepage must be a public https URL"));
            }
        }
        if self.availability.regions.len() > MAX_REGIONS {
            return Err(invalid("availability.regions has too many entries"));
        }
        for region in &self.availability.regions {
            if region.len() != 2 || !region.chars().all(|c| c.is_ascii_uppercase()) {
                return Err(invalid(
                    "availability.regions needs ISO 3166-1 alpha-2 codes",
                ));
            }
        }
        if self.stream.kinds.is_empty() {
            return Err(invalid("stream.kinds needs at least one entry"));
        }
        if let Some(attribution) = &self.legal.attribution {
            if attribution.len() > MAX_ATTRIBUTION_BYTES {
                return Err(invalid("legal.attribution is too long"));
            }
        }
        if self.permissions.storage_kb == 0 || self.permissions.storage_kb > MAX_STORAGE_KB {
            return Err(invalid("permissions.storageKb must be 1 to 1024"));
        }
        if self.permissions.media_origins.is_empty() {
            return Err(invalid(
                "permissions.mediaOrigins needs at least one origin",
            ));
        }
        if self.permissions.media_origins.len() > MAX_MEDIA_ORIGINS {
            return Err(invalid("permissions.mediaOrigins has too many entries"));
        }
        let mut rules = Vec::new();
        for origin in &self.permissions.media_origins {
            let rule = HostRule::parse(origin).ok_or_else(|| {
                invalid("permissions.mediaOrigins must be https origins or subdomain rules")
            })?;
            if denied_media_host(rule.host()) {
                return Err(invalid(
                    "paid-service and DRM hosts are not a legal extension source",
                ));
            }
            if rules.contains(&rule) {
                return Err(invalid(
                    "permissions.mediaOrigins contains a duplicate rule",
                ));
            }
            rules.push(rule);
        }
        Ok(())
    }

    pub fn capabilities(&self) -> Vec<&'static str> {
        self.capabilities
            .iter()
            .map(|capability| capability.as_str())
            .collect()
    }

    pub fn allowed_rules(&self) -> AppResult<Vec<HostRule>> {
        let mut rules = Vec::new();
        for origin in &self.permissions.media_origins {
            let rule = HostRule::parse(origin)
                .ok_or_else(|| invalid("permissions.mediaOrigins is not a usable https rule"))?;
            rules.push(rule);
        }
        Ok(rules)
    }

    pub fn allows_media_url(&self, raw: &str) -> bool {
        let Some(url) = public_https_url(raw) else {
            return false;
        };
        self.allowed_rules()
            .map(|rules| rules.iter().any(|rule| rule.allows(&url)))
            .unwrap_or(false)
    }

    pub fn expected_methods(&self) -> Vec<&'static str> {
        let mut methods = Vec::new();
        for capability in &self.capabilities {
            methods.extend_from_slice(ops_for_capability(*capability));
        }
        methods
    }

    pub fn to_json(&self) -> AppResult<String> {
        serde_json::to_string(self)
            .map_err(|_| invalid("manifest could not be encoded for storage"))
    }

    pub fn from_json(raw: &str) -> AppResult<Self> {
        let manifest: Self = serde_json::from_str(raw)
            .map_err(|_| invalid("stored manifest is not a valid .mqx v1 manifest"))?;
        manifest.validate()?;
        Ok(manifest)
    }
}

fn validate_version(version: &str) -> AppResult<()> {
    let core = version.split(['-', '+']).next().unwrap_or("");
    let parts: Vec<&str> = core.split('.').collect();
    if parts.len() != 3
        || parts.iter().any(|part| {
            part.is_empty() || part.len() > 5 || !part.chars().all(|c| c.is_ascii_digit())
        })
    {
        return Err(invalid("version must be major.minor.patch"));
    }
    Ok(())
}

fn safe_file_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && !value.contains(['/', '\\', ':'])
        && value != "."
        && value != ".."
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

fn denied_media_host(host: &str) -> bool {
    const DENIED: &[&str] = &[
        "netflix.com",
        "hulu.com",
        "disneyplus.com",
        "max.com",
        "hbomax.com",
        "primevideo.com",
        "amazon.com",
        "paramountplus.com",
        "peacocktv.com",
        "tv.apple.com",
        "crunchyroll.com",
        "widevine.com",
        "playready.com",
        "fairplay.com",
    ];
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    DENIED
        .iter()
        .any(|denied| host == *denied || host.ends_with(&format!(".{denied}")))
}

fn invalid(message: impl Into<String>) -> AppError {
    AppError::extension_invalid(format!("Manifest rejected: {}", message.into()))
}

#[cfg(test)]
pub(crate) fn valid_manifest() -> Manifest {
    serde_json::from_value(serde_json::json!({
        "id": "app.marquee.test",
        "name": "Test Provider",
        "version": "1.0.0",
        "apiVersion": "1.0",
        "kind": "provider",
        "entry": "index.js",
        "capabilities": ["catalog", "metadata", "availability", "stream"],
        "metadata": {
            "description": "A test provider.",
            "icon": "icon.png"
        },
        "availability": { "regions": ["US"] },
        "stream": { "kinds": ["mp4"] },
        "legal": { "kind": "public-domain", "attribution": "Test" },
        "permissions": {
            "network": false,
            "mediaOrigins": ["https://example.com"],
            "storageKb": 128
        }
    }))
    .expect("test manifest")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest_with(patch: serde_json::Value) -> Manifest {
        let mut value = serde_json::to_value(valid_manifest()).expect("json");
        let object = value.as_object_mut().expect("object");
        for (key, replacement) in patch.as_object().expect("patch object") {
            object.insert(key.clone(), replacement.clone());
        }
        serde_json::from_value(value).expect("manifest shape")
    }

    #[test]
    fn accepts_the_valid_sample_manifest() {
        let manifest = valid_manifest();
        manifest.validate().expect("valid");
        assert_eq!(
            manifest.capabilities(),
            vec!["catalog", "metadata", "availability", "stream"]
        );
        assert!(manifest.allows_media_url("https://example.com/watch.mp4"));
        assert!(!manifest.allows_media_url("http://example.com/watch.mp4"));
    }

    #[test]
    fn rejects_unknown_api_kind_entry_and_capability() {
        for patch in [
            serde_json::json!({ "apiVersion": "0.9" }),
            serde_json::json!({ "apiVersion": "2.0" }),
            serde_json::json!({ "kind": "metadata" }),
            serde_json::json!({ "entry": "../index.js" }),
        ] {
            assert!(manifest_with(patch).validate().is_err());
        }
        let unknown: Result<Manifest, _> = serde_json::from_value(serde_json::json!({
            "id": "app.marquee.test",
            "name": "Test",
            "version": "1.0.0",
            "apiVersion": "1.0",
            "kind": "provider",
            "entry": "index.js",
            "capabilities": ["tracking"],
            "metadata": { "description": "x" },
            "availability": { "regions": [] },
            "stream": { "kinds": ["mp4"] },
            "legal": { "kind": "public-domain" },
            "permissions": { "network": false, "mediaOrigins": ["https://example.com"], "storageKb": 64 }
        }));
        assert!(unknown.is_err());
    }

    #[test]
    fn accepts_api_1_1_with_opt_in_pstream() {
        let manifest = manifest_with(serde_json::json!({
            "apiVersion": "1.1",
            "capabilities": ["pstream"],
            "legal": { "kind": "third-party-explicit" }
        }));
        manifest.validate().expect("pstream on 1.1 is valid");
        assert_eq!(manifest.capabilities(), vec!["pstream"]);
        assert_eq!(manifest.legal.kind.as_str(), "third-party-explicit");
    }

    #[test]
    fn pstream_needs_api_1_1() {
        let manifest = manifest_with(serde_json::json!({
            "apiVersion": "1.0",
            "capabilities": ["pstream"]
        }));
        assert!(manifest.validate().is_err());
    }

    #[test]
    fn accepts_third_party_explicit_with_warning() {
        let manifest = manifest_with(serde_json::json!({
            "legal": { "kind": "third-party-explicit" }
        }));
        manifest.validate().expect("third-party-explicit is legal");
        assert_eq!(manifest.legal.kind.as_str(), "third-party-explicit");
    }

    #[test]
    fn rejects_paid_and_drm_legal_kinds() {
        for legal in [
            serde_json::json!({ "kind": "paid-service" }),
            serde_json::json!({ "kind": "drm" }),
            serde_json::json!({ "kind": "unknown" }),
        ] {
            let mut value = serde_json::to_value(valid_manifest()).expect("json");
            value["legal"] = legal;
            let parsed: Result<Manifest, _> = serde_json::from_value(value);
            assert!(parsed.is_err(), "a non-legal kind must be rejected");
        }
    }

    #[test]
    fn rejects_unsafe_identity_and_storage_values() {
        for patch in [
            serde_json::json!({ "id": "app.marquee.test/../x" }),
            serde_json::json!({ "id": "App.Marquee.Test" }),
            serde_json::json!({ "version": "1.0" }),
            serde_json::json!({ "permissions": { "network": false, "mediaOrigins": ["https://example.com"], "storageKb": 4096 } }),
            serde_json::json!({ "metadata": { "description": "x", "icon": "/abs/icon.png" } }),
        ] {
            assert!(manifest_with(patch).validate().is_err());
        }
    }

    #[test]
    fn rejects_unsafe_media_origins_and_paid_hosts() {
        for origin in [
            "http://example.com",
            "*",
            "https://example.com/*/x",
            "https://localhost",
            "https://192.168.50.1",
            "https://netflix.com",
            "https://www.disneyplus.com",
        ] {
            let manifest = manifest_with(serde_json::json!({
                "permissions": {
                    "network": true,
                    "mediaOrigins": [origin],
                    "storageKb": 64
                }
            }));
            assert!(manifest.validate().is_err(), "{origin} should be rejected");
        }
    }

    #[test]
    fn accepts_a_subdomain_media_rule() {
        let manifest = manifest_with(serde_json::json!({
            "permissions": {
                "network": true,
                "mediaOrigins": ["https://*.archive.org"],
                "storageKb": 64
            }
        }));
        manifest.validate().expect("subdomain rule");
        assert!(manifest.allows_media_url("https://ia801.us.archive.org/film.mp4"));
        assert!(!manifest.allows_media_url("https://archive.org/film.mp4"));
    }

    #[test]
    fn operations_need_their_declared_capability() {
        assert_eq!(
            ExtensionOp::CatalogSearch.required_capability(),
            Some(Capability::Catalog)
        );
        assert_eq!(
            ExtensionOp::StreamResolve.required_capability(),
            Some(Capability::Stream)
        );
        assert_eq!(
            ExtensionOp::PstreamResolve.required_capability(),
            Some(Capability::Pstream)
        );
        assert!(ExtensionOp::PstreamResolve.is_resolve());
        assert!(ExtensionOp::StreamResolve.is_resolve());
        assert_eq!(ExtensionOp::HealthCheck.required_capability(), None);
        assert!(ExtensionOp::parse("catalog.list").is_some());
        assert!(ExtensionOp::parse("pstream.resolve").is_some());
        assert!(ExtensionOp::parse("shell.exec").is_none());
    }

    #[test]
    fn pstream_embed_is_an_optional_pstream_operation() {
        let op = ExtensionOp::parse("pstream.embed").expect("pstream.embed");
        assert_eq!(op.as_str(), "pstream.embed");
        assert_eq!(op.required_capability(), Some(Capability::Pstream));
        assert!(
            op.is_resolve(),
            "an embed resolve gets the resolve deadline"
        );
        assert!(
            !ops_for_capability(Capability::Pstream).contains(&"pstream.embed"),
            "health must not demand an optional embed resolver"
        );
    }

    #[test]
    fn unknown_fields_are_rejected() {
        let mut value = serde_json::to_value(valid_manifest()).expect("json");
        value["trust"] = serde_json::json!("verified");
        let parsed: Result<Manifest, _> = serde_json::from_value(value);
        assert!(parsed.is_err(), "a manifest cannot claim trust");
    }
}
