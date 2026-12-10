use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{AppError, AppResult};
use crate::ext::manifest::StreamKind;
use crate::ext::net::public_https_url;
use crate::ext::package::ExtPackage;

const MAX_ROWS: usize = 500;
const MAX_PSTREAMS: usize = 100;
const MAX_PSTREAM_EMBEDS: usize = 20;
const MAX_PSTREAM_CAPTIONS: usize = 20;
const MAX_PSTREAM_HEADERS: usize = 16;
const MAX_PSTREAM_HEADER_BYTES: usize = 8 * 1024;
const MAX_HEADER_VALUE_BYTES: usize = 1024;
const MAX_CAPTION_LANG_BYTES: usize = 32;
const MAX_CAPTION_LABEL_BYTES: usize = 200;
const MAX_ID_BYTES: usize = 2048;
const MAX_TITLE_BYTES: usize = 4096;
const MAX_OVERVIEW_BYTES: usize = 32 * 1024;
const MAX_URL_BYTES: usize = 4096;
const MAX_LICENSE_BYTES: usize = 512;
const MAX_PROVIDER_BYTES: usize = 200;
// A row label pays for itself on a menu row. Keep it inside the same byte cap
// the other short provider strings use.
const MAX_SOURCE_LABEL_BYTES: usize = 200;
const MAX_REGIONS: usize = 40;
const MAX_RUNTIME_SEC: u32 = 60 * 60 * 24 * 30;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogItem {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub year: Option<u32>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub overview: Option<String>,
    #[serde(default)]
    pub runtime_sec: Option<u32>,
    #[serde(default)]
    pub artwork_url: Option<String>,
    pub license_label: String,
    pub license_url: String,
    pub source_page: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AvailabilityItem {
    pub id: String,
    pub regions: Vec<String>,
    pub monetization: String,
    pub provider: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamItem {
    pub id: String,
    pub url: String,
    pub kind: StreamKind,
    pub license_label: String,
    pub license_url: String,
    pub source_page: String,
    #[serde(default)]
    pub source_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PstreamHeader {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PstreamCaption {
    pub url: String,
    #[serde(default)]
    pub lang: String,
    #[serde(default)]
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PstreamStream {
    pub url: String,
    pub kind: StreamKind,
    #[serde(default)]
    pub headers: Vec<PstreamHeader>,
    #[serde(default)]
    pub captions: Vec<PstreamCaption>,
    #[serde(default)]
    pub needs_proxy: bool,
    /// Optional quality or source label from the pack. A missing or bad label
    /// is dropped on its own and never drops the row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PstreamResult {
    #[serde(default)]
    pub streams: Vec<PstreamStream>,
    #[serde(default)]
    pub embeds: Vec<String>,
    /// Optional package ids paired by index with `embeds`. Rust, not the
    /// WebView, chooses that package when resolving the selected link.
    #[serde(default)]
    pub embed_resolvers: Vec<Option<String>>,
}

#[derive(Debug, Clone, Default)]
pub struct Validated<T> {
    pub value: T,
    pub dropped: usize,
    pub warnings: Vec<String>,
}

pub fn validate_catalog(value: &Value) -> AppResult<Validated<Vec<CatalogItem>>> {
    let rows = value
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| AppError::extension_invalid("catalog result has no items array."))?;
    let mut result = Validated {
        value: Vec::new(),
        dropped: 0,
        warnings: Vec::new(),
    };
    if rows.len() > MAX_ROWS {
        result.dropped += rows.len() - MAX_ROWS;
        result
            .warnings
            .push(format!("catalog result was truncated to {MAX_ROWS} rows."));
    }
    for (index, row) in rows.iter().take(MAX_ROWS).enumerate() {
        match serde_json::from_value::<CatalogItem>(row.clone()) {
            Ok(item) => match validate_catalog_item(&item) {
                Ok(item) => result.value.push(item),
                Err(reason) => {
                    result.dropped += 1;
                    result
                        .warnings
                        .push(format!("dropped catalog row {}: {reason}", index + 1));
                }
            },
            Err(_) => {
                result.dropped += 1;
                result.warnings.push(format!(
                    "dropped catalog row {}: it does not match the extension API.",
                    index + 1
                ));
            }
        }
    }
    Ok(result)
}

pub fn validate_metadata(value: &Value) -> AppResult<CatalogItem> {
    let item: CatalogItem = serde_json::from_value(value.clone()).map_err(|_| {
        AppError::extension_invalid("metadata result does not match the extension API.")
    })?;
    validate_catalog_item(&item).map_err(AppError::extension_invalid)
}

pub fn validate_availability(value: &Value) -> AppResult<Validated<Vec<AvailabilityItem>>> {
    let rows = value
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| AppError::extension_invalid("availability result has no items array."))?;
    let mut result = Validated {
        value: Vec::new(),
        dropped: 0,
        warnings: Vec::new(),
    };
    if rows.len() > MAX_ROWS {
        result.dropped += rows.len() - MAX_ROWS;
        result.warnings.push(format!(
            "availability result was truncated to {MAX_ROWS} rows."
        ));
    }
    for (index, row) in rows.iter().take(MAX_ROWS).enumerate() {
        match serde_json::from_value::<AvailabilityItem>(row.clone()) {
            Ok(item) => {
                if validate_availability_item(&item).is_some() {
                    result.value.push(item);
                } else {
                    result.dropped += 1;
                    result.warnings.push(format!(
                        "dropped availability row {}: invalid item.",
                        index + 1
                    ));
                }
            }
            Err(_) => {
                result.dropped += 1;
                result.warnings.push(format!(
                    "dropped availability row {}: it does not match the extension API.",
                    index + 1
                ));
            }
        }
    }
    Ok(result)
}

pub fn validate_stream(package: &ExtPackage, value: &Value) -> AppResult<StreamItem> {
    let stream: StreamItem = serde_json::from_value(value.clone()).map_err(|_| {
        AppError::extension_invalid("stream result does not match the extension API.")
    })?;
    validate_id(&stream.id).map_err(AppError::extension_invalid)?;
    if stream.url.len() > MAX_URL_BYTES || stream.url.trim_start().starts_with('-') {
        return Err(AppError::extension_denied("The stream URL is not safe."));
    }
    if !package.manifest.stream.kinds.contains(&stream.kind) {
        return Err(AppError::extension_denied(
            "The stream kind is not declared in the manifest.",
        ));
    }
    if !package.manifest.allows_media_url(&stream.url) {
        return Err(AppError::extension_denied(
            "The stream URL is not in the manifest media origins.",
        ));
    }
    let label = clean_text(&stream.license_label, MAX_LICENSE_BYTES)
        .ok_or_else(|| AppError::extension_invalid("The stream result needs a license label."))?;
    if public_https_url(&stream.license_url).is_none() {
        return Err(AppError::extension_invalid(
            "The stream license URL must be public https.",
        ));
    }
    if public_https_url(&stream.source_page).is_none() {
        return Err(AppError::extension_invalid(
            "The stream source page must be public https.",
        ));
    }
    if clean_text(&stream.source_name, MAX_PROVIDER_BYTES).is_none() {
        return Err(AppError::extension_invalid(
            "The stream result needs a source name.",
        ));
    }
    Ok(StreamItem {
        license_label: label,
        ..stream
    })
}

pub fn validate_pstream(
    package: &ExtPackage,
    value: &Value,
) -> AppResult<Validated<PstreamResult>> {
    let streams = value
        .get("streams")
        .and_then(Value::as_array)
        .ok_or_else(|| AppError::extension_invalid("pstream result has no streams array."))?;
    let mut result = Validated {
        value: PstreamResult {
            streams: Vec::new(),
            embeds: Vec::new(),
            embed_resolvers: Vec::new(),
        },
        dropped: 0,
        warnings: Vec::new(),
    };
    if streams.len() > MAX_PSTREAMS {
        result.dropped += streams.len() - MAX_PSTREAMS;
        result.warnings.push(format!(
            "pstream result was truncated to {MAX_PSTREAMS} rows."
        ));
    }
    for (index, row) in streams.iter().take(MAX_PSTREAMS).enumerate() {
        match validate_pstream_row(package, row) {
            Ok(stream) => result.value.streams.push(stream),
            Err(reason) => {
                result.dropped += 1;
                result
                    .warnings
                    .push(format!("dropped pstream row {}: {reason}", index + 1));
            }
        }
    }
    let embeds = match value.get("embeds") {
        None => Vec::new(),
        Some(Value::Null) => Vec::new(),
        Some(list) => list
            .as_array()
            .ok_or_else(|| AppError::extension_invalid("pstream embeds must be an array."))?
            .clone(),
    };
    if embeds.len() > MAX_PSTREAM_EMBEDS {
        result.dropped += embeds.len() - MAX_PSTREAM_EMBEDS;
        result.warnings.push(format!(
            "pstream embeds were truncated to {MAX_PSTREAM_EMBEDS} rows."
        ));
    }
    let resolver_ids = match value.get("embedResolvers") {
        None | Some(Value::Null) => Vec::new(),
        Some(list) => list
            .as_array()
            .ok_or_else(|| AppError::extension_invalid("pstream embedResolvers must be an array."))?
            .clone(),
    };
    if resolver_ids.len() > embeds.len() {
        return Err(AppError::extension_invalid(
            "pstream embedResolvers cannot outnumber embeds.",
        ));
    }
    for (index, raw) in embeds.iter().take(MAX_PSTREAM_EMBEDS).enumerate() {
        match raw.as_str() {
            Some(url) => {
                let trimmed = url.trim();
                if trimmed.len() > MAX_URL_BYTES || public_https_url(trimmed).is_none() {
                    result.dropped += 1;
                    result.warnings.push(format!(
                        "dropped pstream embed {}: it is not public https.",
                        index + 1
                    ));
                    continue;
                }
                let resolver = match resolver_ids.get(index) {
                    None | Some(Value::Null) => None,
                    Some(Value::String(id)) if valid_embed_resolver_id(id) => Some(id.clone()),
                    Some(_) => {
                        result.dropped += 1;
                        result.warnings.push(format!(
                            "dropped pstream embed {}: its resolver id is not valid.",
                            index + 1
                        ));
                        continue;
                    }
                };
                result.value.embeds.push(trimmed.to_string());
                result.value.embed_resolvers.push(resolver);
            }
            None => {
                result.dropped += 1;
                result.warnings.push(format!(
                    "dropped pstream embed {}: it is not a URL string.",
                    index + 1
                ));
            }
        }
    }
    Ok(result)
}

fn valid_embed_resolver_id(raw: &str) -> bool {
    let id = raw.trim();
    id.len() >= 3
        && id.len() <= 128
        && id.contains('.')
        && id.starts_with(|c: char| c.is_ascii_lowercase())
        && !id.contains("..")
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-' | '_'))
}

fn validate_pstream_row(package: &ExtPackage, row: &Value) -> Result<PstreamStream, String> {
    let url = row
        .get("url")
        .and_then(Value::as_str)
        .ok_or("missing url")?;
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_URL_BYTES {
        return Err("url is not a safe length".to_string());
    }
    if trimmed.trim_start().starts_with('-') {
        return Err("url is not safe".to_string());
    }
    if public_https_url(trimmed).is_none() {
        return Err("url must be public https".to_string());
    }
    if !package.manifest.allows_media_url(trimmed) {
        return Err("url is not in the manifest media origins".to_string());
    }
    let kind_raw = row
        .get("kind")
        .and_then(Value::as_str)
        .ok_or("missing kind")?;
    let kind = match kind_raw {
        "mp4" => StreamKind::Mp4,
        "hls" => StreamKind::Hls,
        _ => return Err("kind must be mp4 or hls".to_string()),
    };
    if !package.manifest.stream.kinds.contains(&kind) {
        return Err("kind is not declared in the manifest".to_string());
    }
    let headers = validate_pstream_headers(row.get("headers"))?;
    let captions = validate_pstream_captions(package, row.get("captions"))?;
    let needs_proxy = !headers.is_empty();
    let source_label = row
        .get("sourceLabel")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|label| {
            !label.is_empty()
                && label.len() <= MAX_SOURCE_LABEL_BYTES
                && !label.chars().any(char::is_control)
        })
        .map(str::to_string);
    Ok(PstreamStream {
        url: trimmed.to_string(),
        kind,
        headers,
        captions,
        needs_proxy,
        source_label,
    })
}

fn is_allowed_pstream_header(name: &str) -> bool {
    matches!(
        name,
        "accept" | "accept-language" | "referer" | "origin" | "user-agent"
    )
}

fn strip_header_value(raw: &str) -> String {
    raw.replace(['\r', '\n', '\0'], "").trim().to_string()
}

fn validate_pstream_headers(raw: Option<&Value>) -> Result<Vec<PstreamHeader>, String> {
    let Some(value) = raw else {
        return Ok(Vec::new());
    };
    if value.is_null() {
        return Ok(Vec::new());
    }
    let map = value.as_object().ok_or("headers must be an object")?;
    if map.len() > MAX_PSTREAM_HEADERS {
        return Err("too many headers".to_string());
    }
    let mut out = Vec::new();
    let mut total: usize = 0;
    for (key, val) in map {
        let name = key.trim().to_ascii_lowercase();
        if !is_allowed_pstream_header(&name) {
            continue;
        }
        let text = val.as_str().ok_or("header value must be a string")?;
        let cleaned = strip_header_value(text);
        if cleaned.is_empty() {
            continue;
        }
        if cleaned.len() > MAX_HEADER_VALUE_BYTES {
            continue;
        }
        total += name.len() + cleaned.len();
        if total > MAX_PSTREAM_HEADER_BYTES {
            return Err("headers are larger than 8 KB".to_string());
        }
        out.push(PstreamHeader {
            name,
            value: cleaned,
        });
    }
    Ok(out)
}

fn validate_pstream_captions(
    package: &ExtPackage,
    raw: Option<&Value>,
) -> Result<Vec<PstreamCaption>, String> {
    let Some(value) = raw else {
        return Ok(Vec::new());
    };
    if value.is_null() {
        return Ok(Vec::new());
    }
    let list = value.as_array().ok_or("captions must be an array")?;
    let mut out = Vec::new();
    for entry in list.iter().take(MAX_PSTREAM_CAPTIONS) {
        let Some(url) = entry.get("url").and_then(Value::as_str) else {
            continue;
        };
        let trimmed = url.trim();
        if trimmed.is_empty()
            || trimmed.len() > MAX_URL_BYTES
            || public_https_url(trimmed).is_none()
            || !package.manifest.allows_media_url(trimmed)
        {
            continue;
        }
        let lang = entry
            .get("lang")
            .and_then(Value::as_str)
            .map(|v| v.trim().chars().take(32).collect::<String>())
            .unwrap_or_default();
        if lang.len() > MAX_CAPTION_LANG_BYTES {
            continue;
        }
        let label = entry
            .get("label")
            .and_then(Value::as_str)
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .map(|v| v.chars().take(MAX_CAPTION_LABEL_BYTES).collect::<String>())
            .unwrap_or_else(|| {
                if lang.is_empty() {
                    "Subtitles".to_string()
                } else {
                    lang.clone()
                }
            });
        out.push(PstreamCaption {
            url: trimmed.to_string(),
            lang,
            label,
        });
    }
    Ok(out)
}

pub fn validate_health_value(value: &Value) -> (bool, String) {
    let ok = value.get("ok").and_then(Value::as_bool).unwrap_or(true);
    let message = value
        .get("message")
        .and_then(Value::as_str)
        .and_then(|value| clean_text(value, 512))
        .unwrap_or_else(|| {
            if ok {
                "The extension loaded and answered its health check.".to_string()
            } else {
                "The extension reported an unhealthy state.".to_string()
            }
        });
    (ok, message)
}

fn validate_catalog_item(item: &CatalogItem) -> Result<CatalogItem, String> {
    let id = validate_id(&item.id)?;
    let title = clean_text(&item.title, MAX_TITLE_BYTES).ok_or("missing title")?;
    let kind = match item.kind.as_deref() {
        None | Some("") => "movie".to_string(),
        Some("movie") => "movie".to_string(),
        Some("series") => "series".to_string(),
        Some("clip") => "clip".to_string(),
        Some(_) => return Err("kind must be movie, series or clip".to_string()),
    };
    let overview = match item.overview.as_deref() {
        Some(value) if value.len() > MAX_OVERVIEW_BYTES => {
            return Err("overview is too long".to_string())
        }
        Some(value) => value.to_string(),
        None => String::new(),
    };
    let year = item.year.unwrap_or(0);
    if year > 3000 {
        return Err("year is not plausible".to_string());
    }
    let runtime_sec = item.runtime_sec.unwrap_or(0);
    if runtime_sec > MAX_RUNTIME_SEC {
        return Err("runtimeSec is too large".to_string());
    }
    let artwork_url = match item.artwork_url.as_deref() {
        None | Some("") => String::new(),
        Some(value) => {
            if value.len() > MAX_URL_BYTES || public_https_url(value).is_none() {
                return Err("artworkUrl must be public https".to_string());
            }
            value.to_string()
        }
    };
    let license_label =
        clean_text(&item.license_label, MAX_LICENSE_BYTES).ok_or("missing licenseLabel")?;
    if public_https_url(&item.license_url).is_none() {
        return Err("licenseUrl must be public https".to_string());
    }
    if public_https_url(&item.source_page).is_none() {
        return Err("sourcePage must be public https".to_string());
    }
    Ok(CatalogItem {
        id,
        title,
        year: Some(year),
        kind: Some(kind),
        overview: Some(overview),
        runtime_sec: Some(runtime_sec),
        artwork_url: Some(artwork_url),
        license_label,
        license_url: item.license_url.clone(),
        source_page: item.source_page.clone(),
    })
}

fn validate_availability_item(item: &AvailabilityItem) -> Option<()> {
    if validate_id(&item.id).is_err() {
        return None;
    }
    if item.regions.is_empty() || item.regions.len() > MAX_REGIONS {
        return None;
    }
    if item
        .regions
        .iter()
        .any(|region| region.len() != 2 || !region.chars().all(|c| c.is_ascii_uppercase()))
    {
        return None;
    }
    if item.monetization != "free" && item.monetization != "library" {
        return None;
    }
    clean_text(&item.provider, MAX_PROVIDER_BYTES)?;
    Some(())
}

fn validate_id(value: &str) -> Result<String, String> {
    let value = value.trim();
    if value.is_empty() || value.len() > MAX_ID_BYTES || value.chars().any(|c| c.is_control()) {
        return Err("id must be a non-empty string".to_string());
    }
    Ok(value.to_string())
}

fn clean_text(value: &str, max_bytes: usize) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.len() > max_bytes {
        return None;
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        return None;
    }
    Some(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ext::builtin::sample_package;
    use serde_json::json;

    fn sample() -> ExtPackage {
        sample_package().expect("sample")
    }

    #[test]
    fn catalog_keeps_good_rows_and_drops_bad_ones() {
        let value = json!({
            "items": [
                {
                    "id": "public-domain:one",
                    "title": "One",
                    "year": 1968,
                    "kind": "movie",
                    "overview": "ok",
                    "runtimeSec": 90,
                    "artworkUrl": "https://archive.org/services/img/one",
                    "licenseLabel": "Public domain",
                    "licenseUrl": "https://creativecommons.org/publicdomain/mark/1.0/",
                    "sourcePage": "https://archive.org/details/one"
                },
                {
                    "id": 7,
                    "title": "Numeric id",
                    "licenseLabel": "x",
                    "licenseUrl": "https://example.com/license",
                    "sourcePage": "https://example.com/source"
                },
                {
                    "id": "bad-url",
                    "title": "Bad URL",
                    "licenseLabel": "x",
                    "licenseUrl": "http://example.com/license",
                    "sourcePage": "https://example.com/source"
                }
            ]
        });
        let result = validate_catalog(&value).expect("catalog");
        assert_eq!(result.value.len(), 1);
        assert_eq!(result.dropped, 2);
        assert_eq!(result.warnings.len(), 2);
        assert_eq!(result.value[0].id, "public-domain:one");
    }

    #[test]
    fn catalog_without_items_is_invalid() {
        assert_eq!(
            validate_catalog(&json!({ "items": "nope" }))
                .expect_err("invalid")
                .code
                .as_str(),
            "EXT_INVALID"
        );
    }

    #[test]
    fn metadata_requires_a_legal_https_item() {
        let value = json!({
            "id": "public-domain:one",
            "title": "One",
            "year": 1968,
            "kind": "movie",
            "overview": "ok",
            "runtimeSec": 90,
            "artworkUrl": "",
            "licenseLabel": "CC0",
            "licenseUrl": "https://creativecommons.org/publicdomain/zero/1.0/",
            "sourcePage": "https://archive.org/details/one"
        });
        assert!(validate_metadata(&value).is_ok());
        let mut bad = value;
        bad["licenseLabel"] = json!("");
        assert!(validate_metadata(&bad).is_err());
    }

    #[test]
    fn availability_requires_free_or_library_rows() {
        let value = json!({
            "items": [
                { "id": "public-domain:one", "regions": ["US"], "monetization": "free", "provider": "Internet Archive" },
                { "id": "public-domain:two", "regions": ["US"], "monetization": "rent", "provider": "Paid" }
            ]
        });
        let result = validate_availability(&value).expect("availability");
        assert_eq!(result.value.len(), 1);
        assert_eq!(result.dropped, 1);
    }

    #[test]
    fn stream_must_stay_inside_the_manifest_media_origins() {
        let package = sample();
        let value = json!({
            "id": "public-domain:night-of-the-living-dead-1968",
            "url": "https://media.w3.org/2010/05/sintel/trailer.mp4",
            "kind": "mp4",
            "licenseLabel": "CC BY 3.0",
            "licenseUrl": "https://creativecommons.org/licenses/by/3.0/",
            "sourcePage": "https://media.w3.org/2010/05/sintel/",
            "sourceName": "W3C"
        });
        assert!(validate_stream(&package, &value).is_ok());

        let mut bad = value.clone();
        bad["url"] = json!("https://netflix.com/watch/1.mp4");
        assert_eq!(
            validate_stream(&package, &bad)
                .expect_err("denied")
                .code
                .as_str(),
            "EXT_DENIED"
        );

        let mut http = value;
        http["url"] = json!("http://media.w3.org/trailer.mp4");
        assert_eq!(
            validate_stream(&package, &http)
                .expect_err("denied")
                .code
                .as_str(),
            "EXT_DENIED"
        );
    }

    #[test]
    fn stream_rejects_undeclared_kinds_and_missing_licenses() {
        let package = sample();
        let base = json!({
            "id": "public-domain:night-of-the-living-dead-1968",
            "url": "https://media.w3.org/2010/05/sintel/trailer.mp4",
            "kind": "hls",
            "licenseLabel": "CC BY 3.0",
            "licenseUrl": "https://creativecommons.org/licenses/by/3.0/",
            "sourcePage": "https://media.w3.org/2010/05/sintel/",
            "sourceName": "W3C"
        });
        assert!(validate_stream(&package, &base).is_err());

        let mut no_license = base;
        no_license["kind"] = json!("mp4");
        no_license["licenseLabel"] = json!("");
        assert!(validate_stream(&package, &no_license).is_err());
    }

    #[test]
    fn pstream_keeps_good_rows_and_drops_bad_ones() {
        let package = sample();
        let value = json!({
            "streams": [
                {
                    "url": "https://media.w3.org/2010/05/sintel/trailer.mp4",
                    "kind": "mp4",
                    "headers": { "referer": "https://media.w3.org/" },
                    "captions": [
                        {
                            "url": "https://media.w3.org/2010/05/sintel/captions.vtt",
                            "lang": "en",
                            "label": "English"
                        }
                    ]
                },
                {
                    "url": "https://evil.example/clip.mp4",
                    "kind": "mp4"
                },
                {
                    "url": "http://media.w3.org/trailer.mp4",
                    "kind": "mp4"
                }
            ],
            "embeds": ["https://media.w3.org/2010/05/sintel/", "http://bad.example/"]
        });
        let result = validate_pstream(&package, &value).expect("pstream");
        assert_eq!(result.value.streams.len(), 1);
        assert_eq!(result.value.streams[0].kind, StreamKind::Mp4);
        assert!(result.value.streams[0].needs_proxy);
        assert_eq!(result.value.streams[0].captions.len(), 1);
        assert_eq!(result.value.embeds.len(), 1);
        assert_eq!(result.dropped, 3);
        assert_eq!(result.warnings.len(), 3);
    }

    #[test]
    fn pstream_keeps_a_valid_source_label_and_drops_a_bad_one() {
        let package = sample();
        let base = json!({
            "url": "https://media.w3.org/2010/05/sintel/trailer.mp4",
            "kind": "mp4"
        });
        let mut with_label = base.clone();
        with_label["sourceLabel"] = json!(" NetMirror 1080P ");
        let result =
            validate_pstream(&package, &json!({ "streams": [with_label] })).expect("label");
        assert_eq!(result.value.streams.len(), 1);
        assert_eq!(
            result.value.streams[0].source_label.as_deref(),
            Some("NetMirror 1080P")
        );
        assert!(!result.value.streams[0].needs_proxy);

        let mut control = base.clone();
        control["sourceLabel"] = json!("1080P\u{0007}");
        let result =
            validate_pstream(&package, &json!({ "streams": [control] })).expect("control label");
        assert_eq!(result.value.streams.len(), 1);
        assert_eq!(result.value.streams[0].source_label, None);

        let mut overlong = base.clone();
        overlong["sourceLabel"] = json!("x".repeat(MAX_SOURCE_LABEL_BYTES + 1));
        let result =
            validate_pstream(&package, &json!({ "streams": [overlong] })).expect("overlong label");
        assert_eq!(result.value.streams.len(), 1);
        assert_eq!(result.value.streams[0].source_label, None);

        let result = validate_pstream(&package, &json!({ "streams": [base] })).expect("no label");
        assert_eq!(result.value.streams.len(), 1);
        assert_eq!(result.value.streams[0].source_label, None);
    }

    #[test]
    fn pstream_without_streams_is_invalid() {
        let package = sample();
        assert_eq!(
            validate_pstream(&package, &json!({ "streams": "nope" }))
                .expect_err("invalid")
                .code
                .as_str(),
            "EXT_INVALID"
        );
        assert!(validate_pstream(&package, &json!({})).is_err());
    }

    #[test]
    fn pstream_pairs_an_embed_with_a_valid_installed_resolver_id() {
        let package = sample();
        let value = json!({
            "streams": [],
            "embeds": ["https://media.w3.org/2010/05/sintel/"],
            "embedResolvers": ["app.marquee.fork-nova"]
        });
        let result = validate_pstream(&package, &value).expect("pstream");
        assert_eq!(result.value.embeds.len(), 1);
        assert_eq!(
            result.value.embed_resolvers,
            vec![Some("app.marquee.fork-nova".to_string())]
        );
    }

    #[test]
    fn pstream_drops_an_embed_with_an_unsafe_resolver_id() {
        let package = sample();
        let value = json!({
            "streams": [],
            "embeds": ["https://media.w3.org/2010/05/sintel/"],
            "embedResolvers": ["../arbitrary-package"]
        });
        let result = validate_pstream(&package, &value).expect("pstream");
        assert!(result.value.embeds.is_empty());
        assert_eq!(result.dropped, 1);
        assert!(result.warnings[0].contains("resolver id"));
    }

    #[test]
    fn pstream_strips_headers_and_caps() {
        let package = sample();
        let value = json!({
            "streams": [{
                "url": "https://media.w3.org/2010/05/sintel/trailer.mp4",
                "kind": "mp4",
                "headers": {
                    "referer": "https://media.w3.org/\r\n",
                    "x-evil": "drop me",
                    "origin": "https://media.w3.org"
                }
            }]
        });
        let result = validate_pstream(&package, &value).expect("headers");
        assert_eq!(result.value.streams.len(), 1);
        let headers = &result.value.streams[0].headers;
        assert_eq!(headers.len(), 2);
        assert!(headers.iter().all(|h| h.name != "x-evil"));
        assert!(headers.iter().all(|h| !h.value.contains('\n')));
    }

    #[test]
    fn pstream_rejects_too_many_headers() {
        let package = sample();
        let mut headers = serde_json::Map::new();
        for i in 0..20 {
            headers.insert(format!("x-{i}"), json!("v"));
        }
        headers.insert("referer".to_string(), json!("https://media.w3.org/"));
        let value = json!({
            "streams": [{
                "url": "https://media.w3.org/2010/05/sintel/trailer.mp4",
                "kind": "mp4",
                "headers": headers
            }]
        });
        let result = validate_pstream(&package, &value).expect("checked");
        assert_eq!(result.value.streams.len(), 0);
        assert_eq!(result.dropped, 1);
    }
}
