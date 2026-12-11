use std::net::{Ipv4Addr, Ipv6Addr};

use serde::Serialize;
use url::{Host, Url};

use crate::error::{AppError, AppResult};

/// The first playable title is a verified public-domain film. Only ids in
/// `BUILTIN_SOURCES` can produce a plan; nothing from the WebView is opened.
pub const NIGHT_OF_THE_LIVING_DEAD_ID: &str = "builtin:night-of-the-living-dead-1968";

/// A generated, CC0 test-pattern MKV compiled into the server binary. It is the
/// first end-to-end proof of the server-side native route and carries no
/// third-party content.
pub const NATIVE_SAMPLE_ID: &str = "builtin:native-sample";

const ARCHIVE_ITEM_PAGE: &str = "https://archive.org/details/night-of-the-living-dead-1968_202508";
const ARCHIVE_POSTER: &str =
    "https://archive.org/download/night-of-the-living-dead-1968_202508/night-of-the-living-dead-1968_202508.thumbs/Night%20of%20the%20Living%20Dead%201968_000475.jpg";

const MEDIA_HOSTS: &[&str] = &[
    "archive.org",
    "media.w3.org",
    "interactive-examples.mdn.mozilla.net",
];
const SOURCE_HOSTS: &[&str] = &[
    "archive.org",
    "creativecommons.org",
    "media.w3.org",
    "developer.mozilla.org",
];

const PAID_SERVICE_HOSTS: &[&str] = &[
    "netflix.com",
    "hulu.com",
    "disneyplus.com",
    "max.com",
    "hbomax.com",
    "primevideo.com",
    "amazon.com",
    "peacocktv.com",
    "paramountplus.com",
    "apple.com",
    "crunchyroll.com",
    "justwatch.com",
    "themoviedb.org",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PlaybackKind {
    Mp4,
    Webm,
    /// Reserved for the HLS path. No built-in HLS source ships yet.
    #[allow(dead_code)]
    Hls,
    /// A direct file the WebView cannot be trusted to decode. Only the native
    /// player opens it, and it never reaches a `<video>` element.
    Mkv,
}

/// Who decodes a variant. `Web` is the HTML5 or hls.js path. `Native` means
/// the embedded libmpv surface, opened by an opaque session id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum PlaybackDecoder {
    #[default]
    Web,
    Native,
}

/// How much is known about a variant's container and codecs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum FormatConfidence {
    Known,
    Declared,
    #[default]
    Unknown,
}

/// A safe format summary for picker labels and decoder routing. It never
/// carries a path, a URL or a codec profile string from a file header.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackFormatHint {
    pub container: Option<String>,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub confidence: FormatConfidence,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackSubtitle {
    /// Stable id for selecting one track. Two tracks can share a language.
    pub id: String,
    pub language: String,
    pub label: String,
    /// Empty for an image track. Text tracks carry a proxied WebVTT URL.
    pub url: String,
    /// Plex image subtitles are rendered into the video by the server. They
    /// have no fetchable URL and are never attached as a `<track>`.
    pub burn_in: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackHeader {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackVariant {
    pub id: String,
    pub label: String,
    pub url: String,
    pub kind: PlaybackKind,
    pub decoder: PlaybackDecoder,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<PlaybackFormatHint>,
    /// Opaque TEXT handle for the native surface, 32 lowercase hex. The
    /// WebView never sees the URL behind it in a native command.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub native_session_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<i64>,
    /// Bits per second, when the server reports it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bitrate: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackPlan {
    pub title_id: String,
    pub title: String,
    pub year: i64,
    pub url: String,
    pub kind: PlaybackKind,
    pub variants: Vec<PlaybackVariant>,
    pub default_variant_id: String,
    pub duration_sec: i64,
    pub poster: String,
    pub subtitles: Vec<PlaybackSubtitle>,
    pub headers: Vec<PlaybackHeader>,
    pub license_label: String,
    pub license_url: String,
    pub source_page: String,
    pub source_name: String,
    /// Jellyfin-only fields. Built-in sources leave them absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub play_session_id: Option<String>,
    /// The server's media source id for playback reports. It is not the player
    /// variant id, which also carries the chosen quality suffix.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub media_source_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resume_position_sec: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackSourceLink {
    pub url: String,
    pub display_host: String,
}

struct BuiltinSource {
    title_id: &'static str,
    title: &'static str,
    year: i64,
    url: &'static str,
    kind: PlaybackKind,
    decoder: PlaybackDecoder,
    duration_sec: i64,
    poster: &'static str,
    subtitles: &'static [(&'static str, &'static str, &'static str)],
    headers: &'static [(&'static str, &'static str)],
    license_label: &'static str,
    license_url: &'static str,
    source_page: &'static str,
    source_name: &'static str,
}

const BUILTIN_SOURCES: &[BuiltinSource] = &[
    BuiltinSource {
        title_id: NIGHT_OF_THE_LIVING_DEAD_ID,
        title: "Night of the Living Dead",
        year: 1968,
        url: "https://archive.org/download/night-of-the-living-dead-1968_202508/Night%20of%20the%20Living%20Dead%201968.mp4",
        kind: PlaybackKind::Mp4,
        decoder: PlaybackDecoder::Web,
        duration_sec: 5717,
        poster: ARCHIVE_POSTER,
        subtitles: &[],
        headers: &[],
        license_label: "Public domain in the United States · Public Domain Mark 1.0",
        license_url: "https://creativecommons.org/publicdomain/mark/1.0/",
        source_page: ARCHIVE_ITEM_PAGE,
        source_name: "Internet Archive",
    },
    BuiltinSource {
        title_id: "builtin:sintel-trailer",
        title: "Sintel trailer",
        year: 2010,
        url: "https://media.w3.org/2010/05/sintel/trailer.mp4",
        kind: PlaybackKind::Mp4,
        decoder: PlaybackDecoder::Web,
        duration_sec: 52,
        poster: "",
        subtitles: &[],
        headers: &[],
        license_label: "CC BY 3.0 · Blender Foundation",
        license_url: "https://creativecommons.org/licenses/by/3.0/",
        source_page: "https://media.w3.org/2010/05/sintel/",
        source_name: "W3C media examples",
    },
    BuiltinSource {
        title_id: "builtin:flower",
        title: "Flower",
        year: 0,
        url: "https://interactive-examples.mdn.mozilla.net/media/cc0-videos/flower.mp4",
        kind: PlaybackKind::Mp4,
        decoder: PlaybackDecoder::Web,
        duration_sec: 30,
        poster: "",
        subtitles: &[],
        headers: &[],
        license_label: "CC0 1.0 · MDN Web Docs",
        license_url: "https://creativecommons.org/publicdomain/zero/1.0/",
        source_page: "https://developer.mozilla.org/en-US/docs/Web/HTML/Element/video",
        source_name: "MDN Web Docs",
    },
    BuiltinSource {
        title_id: NATIVE_SAMPLE_ID,
        title: "Native playback sample",
        year: 2026,
        url: "native:fixture",
        kind: PlaybackKind::Mkv,
        decoder: PlaybackDecoder::Native,
        duration_sec: 8,
        poster: "",
        subtitles: &[],
        headers: &[],
        license_label: "CC0 1.0 · Generated test pattern",
        license_url: "https://creativecommons.org/publicdomain/zero/1.0/",
        source_page: "https://creativecommons.org/publicdomain/zero/1.0/",
        source_name: "Marquee Self-Hosted",
    },
];

/// Resolve a title id to a validated built-in plan.
///
/// The WebView never supplies a URL. Unknown ids, paid services, non-https
/// links, userinfo, private hosts and non-default ports are rejected here.
pub fn plan_for_title(title_id: &str) -> AppResult<PlaybackPlan> {
    plan_for_title_with_quality(title_id, "auto")
}

/// Resolve a built-in plan and choose its default variant for one quality
/// preference. Built-in records carry a single original variant today.
pub fn plan_for_title_with_quality(title_id: &str, quality: &str) -> AppResult<PlaybackPlan> {
    let title_id = title_id.trim();
    if title_id.is_empty() || title_id.len() > 200 {
        return Err(AppError::playback_rejected(
            "That title id cannot be played.",
        ));
    }
    let source = BUILTIN_SOURCES
        .iter()
        .find(|source| source.title_id == title_id)
        .ok_or_else(|| {
            AppError::playback_rejected(
                "That title has no verified, built-in source that Marquee may play.",
            )
        })?;

    if !source.poster.is_empty() {
        validate_https_url(source.poster, "The poster link", MEDIA_HOSTS)?;
    }
    validate_https_url(source.license_url, "The license link", SOURCE_HOSTS)?;
    validate_https_url(source.source_page, "The source page", SOURCE_HOSTS)?;
    if source.duration_sec <= 0 {
        return Err(AppError::playback_rejected(
            "The built-in source has no valid duration.",
        ));
    }
    if source.decoder == PlaybackDecoder::Native {
        if source.url != "native:fixture" {
            return Err(AppError::playback_rejected(
                "The built-in native source has an invalid fixture address.",
            ));
        }
    } else {
        validate_https_url(source.url, "The playback link", MEDIA_HOSTS)?;
    }

    let subtitles = source
        .subtitles
        .iter()
        .enumerate()
        .map(|(index, (language, label, url))| {
            validate_https_url(url, "The subtitle link", MEDIA_HOSTS)?;
            Ok(PlaybackSubtitle {
                id: format!("builtin-{index}"),
                language: (*language).to_string(),
                label: (*label).to_string(),
                url: (*url).to_string(),
                burn_in: false,
            })
        })
        .collect::<AppResult<Vec<_>>>()?;

    let headers = source
        .headers
        .iter()
        .map(|(name, value)| {
            if name.is_empty()
                || name.len() > 64
                || !name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
            {
                return Err(AppError::playback_rejected(
                    "The built-in source has an invalid request header.",
                ));
            }
            if value.len() > 1024 || value.contains(['\r', '\n']) {
                return Err(AppError::playback_rejected(
                    "The built-in source has an invalid request header value.",
                ));
            }
            Ok(PlaybackHeader {
                name: (*name).to_string(),
                value: (*value).to_string(),
            })
        })
        .collect::<AppResult<Vec<_>>>()?;

    let variants = vec![PlaybackVariant {
        id: "original".to_string(),
        label: "Original".to_string(),
        url: source.url.to_string(),
        kind: source.kind,
        decoder: source.decoder,
        format: (source.decoder == PlaybackDecoder::Native).then(|| PlaybackFormatHint {
            container: Some("mkv".to_string()),
            video_codec: Some("h264".to_string()),
            audio_codec: Some("aac".to_string()),
            confidence: FormatConfidence::Known,
        }),
        native_session_id: None,
        height: None,
        bitrate: None,
    }];
    let default_variant_id = pick_default_variant(&variants, quality)
        .map(|variant| variant.id.clone())
        .unwrap_or_else(|| "original".to_string());

    Ok(PlaybackPlan {
        title_id: source.title_id.to_string(),
        title: source.title.to_string(),
        year: source.year,
        url: source.url.to_string(),
        kind: source.kind,
        variants,
        default_variant_id,
        duration_sec: source.duration_sec,
        poster: source.poster.to_string(),
        subtitles,
        headers,
        license_label: source.license_label.to_string(),
        license_url: source.license_url.to_string(),
        source_page: source.source_page.to_string(),
        source_name: source.source_name.to_string(),
        play_session_id: None,
        media_source_id: None,
        item_id: None,
        server_id: None,
        resume_position_sec: None,
    })
}

/// Choose the default variant for a saved quality preference.
///
/// `auto` caps at 1080p and takes the best stream at or below it. `4k` takes
/// the largest stream. The named heights take the best stream at or below the
/// target, then the smallest stream above it. Higher bitrate breaks a tie.
pub fn pick_default_variant<'a>(
    variants: &'a [PlaybackVariant],
    quality: &str,
) -> Option<&'a PlaybackVariant> {
    let quality = quality.trim().to_ascii_lowercase();
    let target = match quality.as_str() {
        "4k" => Some(2160),
        "1080p" => Some(1080),
        "720p" => Some(720),
        "480p" => Some(480),
        _ => None,
    };
    let height = |variant: &PlaybackVariant| variant.height.unwrap_or(0);

    if target == Some(2160) {
        return variants
            .iter()
            .max_by_key(|variant| (height(variant), variant.bitrate.unwrap_or(0)));
    }

    let ceiling = target.unwrap_or(1080);
    if let Some(best) = variants
        .iter()
        .filter(|variant| height(variant) > 0 && height(variant) <= ceiling)
        .max_by_key(|variant| (height(variant), variant.bitrate.unwrap_or(0)))
    {
        return Some(best);
    }

    // Nothing at or below the target. For a named height use the smallest
    // stream above it; for auto the same rule applies when every stream is 4K.
    variants
        .iter()
        .filter(|variant| height(variant) > 0)
        .min_by_key(|variant| (height(variant), variant.bitrate.unwrap_or(0)))
        .or_else(|| variants.first())
}

/// The one browser link a built-in title may open, resolved by title id.
pub fn source_page_for_title(title_id: &str) -> AppResult<PlaybackSourceLink> {
    let plan = plan_for_title(title_id)?;
    let url = Url::parse(&plan.source_page)
        .map_err(|_| AppError::playback_rejected("The source page is not a valid URL."))?;
    let display_host = url
        .host_str()
        .map(str::to_string)
        .ok_or_else(|| AppError::playback_rejected("The source page has no host."))?;
    Ok(PlaybackSourceLink {
        url: plan.source_page,
        display_host,
    })
}

fn validate_https_url(raw: &str, field: &str, allowed_hosts: &[&str]) -> AppResult<Url> {
    if raw.len() > 2048 {
        return Err(AppError::playback_rejected(format!("{field} is too long.")));
    }
    let url = Url::parse(raw)
        .map_err(|_| AppError::playback_rejected(format!("{field} is not a valid URL.")))?;

    if url.scheme() != "https" {
        return Err(AppError::playback_rejected(format!(
            "{field} must use https."
        )));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(AppError::playback_rejected(format!(
            "{field} cannot include a username or password."
        )));
    }
    if url.port().is_some_and(|port| port != 443) {
        return Err(AppError::playback_rejected(format!(
            "{field} must use the default https port."
        )));
    }

    match url.host() {
        Some(Host::Domain(domain)) => {
            let host = domain.trim_end_matches('.').to_ascii_lowercase();
            if is_private_hostname(&host) {
                return Err(AppError::playback_rejected(format!(
                    "{field} points at a private host."
                )));
            }
            if is_paid_service_host(&host) {
                return Err(AppError::playback_rejected(
                    "Paid-service links are not played in Marquee.",
                ));
            }
            if !host_allowed(&host, allowed_hosts) {
                return Err(AppError::playback_rejected(format!(
                    "{field} is not on the built-in allowlist."
                )));
            }
        }
        Some(Host::Ipv4(address)) => {
            if private_ipv4(address) {
                return Err(AppError::playback_rejected(format!(
                    "{field} points at a private host."
                )));
            }
            return Err(AppError::playback_rejected(format!(
                "{field} is not on the built-in allowlist."
            )));
        }
        Some(Host::Ipv6(address)) => {
            if private_ipv6(address) {
                return Err(AppError::playback_rejected(format!(
                    "{field} points at a private host."
                )));
            }
            return Err(AppError::playback_rejected(format!(
                "{field} is not on the built-in allowlist."
            )));
        }
        None => return Err(AppError::playback_rejected(format!("{field} has no host."))),
    }

    Ok(url)
}

fn host_allowed(host: &str, allowed: &[&str]) -> bool {
    allowed
        .iter()
        .any(|base| host == *base || host.ends_with(&format!(".{base}")))
}

fn is_private_hostname(host: &str) -> bool {
    host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
        || host == "internal"
        || host.parse::<Ipv4Addr>().is_ok_and(private_ipv4)
        || host.parse::<Ipv6Addr>().is_ok_and(private_ipv6)
}

fn is_paid_service_host(host: &str) -> bool {
    PAID_SERVICE_HOSTS
        .iter()
        .any(|paid| host == *paid || host.ends_with(&format!(".{paid}")))
}

fn private_ipv4(address: Ipv4Addr) -> bool {
    address.is_private()
        || address.is_loopback()
        || address.is_link_local()
        || address.is_broadcast()
        || address.is_unspecified()
        || address.is_multicast()
}

fn private_ipv6(address: Ipv6Addr) -> bool {
    let first = address.segments()[0];
    address.is_loopback()
        || address.is_unspecified()
        || address.is_multicast()
        || (first & 0xfe00) == 0xfc00
        || (first & 0xffc0) == 0xfe80
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;

    fn rejected(url: &str) -> AppError {
        validate_https_url(url, "The playback link", MEDIA_HOSTS).expect_err("must reject")
    }

    #[test]
    fn the_public_domain_film_plan_is_valid() {
        let plan = plan_for_title(NIGHT_OF_THE_LIVING_DEAD_ID).expect("film plan");
        assert_eq!(plan.title, "Night of the Living Dead");
        assert_eq!(plan.kind, PlaybackKind::Mp4);
        assert_eq!(plan.duration_sec, 5717);
        assert!(plan.url.starts_with("https://archive.org/download/"));
        assert!(plan.poster.starts_with("https://archive.org/download/"));
        assert!(plan.license_label.contains("Public domain"));
        assert!(plan
            .source_page
            .contains("night-of-the-living-dead-1968_202508"));
        assert!(plan.headers.is_empty());
        assert!(plan.subtitles.is_empty());
        assert_eq!(plan.variants.len(), 1);
        assert_eq!(plan.variants[0].label, "Original");
        assert_eq!(plan.default_variant_id, "original");
        assert_eq!(plan.variants[0].url, plan.url);
    }

    #[test]
    fn playback_plan_serializes_variants_in_camel_case() {
        let plan = plan_for_title(NIGHT_OF_THE_LIVING_DEAD_ID).expect("film plan");
        let json = serde_json::to_string(&plan).expect("plan json");
        assert!(json.contains("\"defaultVariantId\":\"original\""));
        assert!(json.contains("\"variants\":["));
        assert!(!json.contains("default_variant_id"));
        assert!(!json.contains("play_session_id"));
    }

    fn ranked_variant(id: &str, height: i64, bitrate: i64) -> PlaybackVariant {
        PlaybackVariant {
            id: id.to_string(),
            label: format!("{height}p"),
            url: format!("https://media.w3.org/{id}.mp4"),
            kind: PlaybackKind::Mp4,
            decoder: PlaybackDecoder::Web,
            format: None,
            native_session_id: None,
            height: Some(height),
            bitrate: Some(bitrate),
        }
    }

    #[test]
    fn default_quality_ranks_variants() {
        let variants = vec![
            ranked_variant("uhd", 2160, 20_000_000),
            ranked_variant("fhd", 1080, 8_000_000),
            ranked_variant("hd", 720, 4_000_000),
            ranked_variant("sd", 480, 1_500_000),
        ];

        let pick = |quality: &str| {
            pick_default_variant(&variants, quality)
                .expect("variant")
                .id
                .clone()
        };
        assert_eq!(pick("auto"), "fhd");
        assert_eq!(pick("4k"), "uhd");
        assert_eq!(pick("1080p"), "fhd");
        assert_eq!(pick("720p"), "hd");
        assert_eq!(pick("480p"), "sd");
        assert_eq!(pick("unexpected"), "fhd");

        let high_and_low = vec![
            ranked_variant("uhd", 2160, 20_000_000),
            ranked_variant("sd", 480, 1_500_000),
        ];
        assert_eq!(
            pick_default_variant(&high_and_low, "1080p")
                .expect("next lower")
                .id,
            "sd"
        );
        assert_eq!(
            pick_default_variant(&high_and_low, "auto")
                .expect("highest under the cap")
                .id,
            "sd"
        );

        let uhd_only = vec![ranked_variant("uhd", 2160, 20_000_000)];
        assert_eq!(
            pick_default_variant(&uhd_only, "auto")
                .expect("smallest above")
                .id,
            "uhd"
        );

        let same_height = vec![
            ranked_variant("hd-low", 720, 2_000_000),
            ranked_variant("hd-high", 720, 6_000_000),
        ];
        assert_eq!(
            pick_default_variant(&same_height, "720p")
                .expect("bitrate tie")
                .id,
            "hd-high"
        );
        assert!(pick_default_variant(&[], "auto").is_none());
    }

    #[test]
    fn every_builtin_source_resolves_to_a_safe_https_plan() {
        assert_eq!(BUILTIN_SOURCES.len(), 4);
        for source in BUILTIN_SOURCES {
            let plan = plan_for_title(source.title_id).expect("built-in plan");
            assert_eq!(plan.title_id, source.title_id);
            assert_eq!(plan.kind, source.kind);
            assert!(plan.duration_sec > 0);
            if source.decoder == PlaybackDecoder::Native {
                assert_eq!(plan.url, "native:fixture");
                assert_eq!(plan.variants[0].decoder, PlaybackDecoder::Native);
                assert_eq!(
                    plan.variants[0]
                        .format
                        .as_ref()
                        .and_then(|format| format.container.as_deref()),
                    Some("mkv")
                );
                continue;
            }
            assert!(plan.url.starts_with("https://"));
            validate_https_url(&plan.url, "The playback link", MEDIA_HOSTS).expect("media link");
            if !plan.poster.is_empty() {
                validate_https_url(&plan.poster, "The poster link", MEDIA_HOSTS)
                    .expect("poster link");
            }
        }
    }

    #[test]
    fn native_sample_plan_is_native_until_the_server_rewrites_it() {
        let plan = plan_for_title(NATIVE_SAMPLE_ID).expect("native sample plan");
        assert_eq!(plan.kind, PlaybackKind::Mkv);
        assert_eq!(plan.variants.len(), 1);
        assert_eq!(plan.variants[0].decoder, PlaybackDecoder::Native);
        assert_eq!(plan.variants[0].url, "native:fixture");
        assert!(plan.variants[0].native_session_id.is_none());
        assert_eq!(plan.duration_sec, 8);
        assert!(plan.headers.is_empty());
        assert!(plan.subtitles.is_empty());
    }

    #[test]
    fn unknown_and_empty_ids_are_rejected() {
        for id in ["", "tmdb:movie:550", "builtin:not-a-source", "   "] {
            let error = plan_for_title(id).expect_err("unknown id");
            assert_eq!(error.code, ErrorCode::PlaybackRejected);
        }
    }

    #[test]
    fn source_page_is_resolved_by_title_id_only() {
        let link = source_page_for_title(NIGHT_OF_THE_LIVING_DEAD_ID).expect("source page");
        assert_eq!(link.display_host, "archive.org");
        assert!(link.url.starts_with(ARCHIVE_ITEM_PAGE));
        assert!(source_page_for_title("https://evil.example/film.mp4").is_err());
    }

    #[test]
    fn non_https_links_are_rejected() {
        for url in [
            "http://archive.org/film.mp4",
            "file:///C:/film.mp4",
            "javascript:alert(1)",
            "data:video/mp4;base64,AAAA",
        ] {
            assert_eq!(rejected(url).code, ErrorCode::PlaybackRejected);
        }
    }

    #[test]
    fn userinfo_is_rejected() {
        for url in [
            "https://user:secret@archive.org/film.mp4",
            "https://user@archive.org/film.mp4",
        ] {
            let error = rejected(url);
            assert_eq!(error.code, ErrorCode::PlaybackRejected);
            assert!(error.message.contains("username or password"));
        }
    }

    #[test]
    fn private_hosts_are_rejected() {
        for url in [
            "https://localhost/film.mp4",
            "https://player.localhost/film.mp4",
            "https://nas.local/film.mp4",
            "https://127.0.0.1/film.mp4",
            "https://10.50.0.4/film.mp4",
            "https://192.168.50.20/film.mp4",
            "https://169.254.1.4/film.mp4",
            "https://[::1]/film.mp4",
            "https://[fd00::1]/film.mp4",
        ] {
            let error = rejected(url);
            assert_eq!(error.code, ErrorCode::PlaybackRejected);
            assert!(error.message.contains("private host"));
        }
    }

    #[test]
    fn non_default_ports_are_rejected() {
        assert_eq!(
            rejected("https://archive.org:8080/film.mp4").code,
            ErrorCode::PlaybackRejected
        );
        assert!(validate_https_url(
            "https://archive.org:443/film.mp4",
            "The playback link",
            MEDIA_HOSTS
        )
        .is_ok());
    }

    #[test]
    fn paid_services_are_rejected() {
        for url in [
            "https://www.netflix.com/watch/123",
            "https://www.hulu.com/watch/123",
            "https://play.max.com/show/123",
            "https://www.primevideo.com/detail/123",
            "https://tv.apple.com/us/movie/123",
            "https://www.crunchyroll.com/watch/123",
        ] {
            let error = rejected(url);
            assert_eq!(error.code, ErrorCode::PlaybackRejected);
            assert!(error.message.contains("Paid-service"));
        }
    }

    #[test]
    fn playback_kinds_serialize_lowercase() {
        assert_eq!(
            serde_json::to_string(&PlaybackKind::Mp4).expect("mp4"),
            "\"mp4\""
        );
        assert_eq!(
            serde_json::to_string(&PlaybackKind::Webm).expect("webm"),
            "\"webm\""
        );
        assert_eq!(
            serde_json::to_string(&PlaybackKind::Hls).expect("hls"),
            "\"hls\""
        );
        assert_eq!(
            serde_json::to_string(&PlaybackKind::Mkv).expect("mkv"),
            "\"mkv\""
        );
    }

    #[test]
    fn native_variant_serializes_route_fields_and_omits_empty_ones() {
        let native = PlaybackVariant {
            id: "part".to_string(),
            label: "Source".to_string(),
            url: "http://127.0.0.1:45000/token/library/parts/1/film.mkv".to_string(),
            kind: PlaybackKind::Mkv,
            decoder: PlaybackDecoder::Native,
            format: Some(PlaybackFormatHint {
                container: Some("mkv".to_string()),
                video_codec: Some("h264".to_string()),
                audio_codec: Some("ac3".to_string()),
                confidence: FormatConfidence::Known,
            }),
            native_session_id: Some("0123456789abcdef0123456789abcdef".to_string()),
            height: Some(1080),
            bitrate: None,
        };
        let value = serde_json::to_value(&native).expect("native variant");
        assert_eq!(value["decoder"], "native");
        assert_eq!(value["kind"], "mkv");
        assert_eq!(value["format"]["container"], "mkv");
        assert_eq!(value["format"]["videoCodec"], "h264");
        assert_eq!(value["format"]["confidence"], "known");
        assert_eq!(value["nativeSessionId"], "0123456789abcdef0123456789abcdef");
        assert!(value.get("bitrate").is_none());
        assert!(value["nativeSessionId"].is_string());

        let web = PlaybackVariant {
            decoder: PlaybackDecoder::Web,
            format: None,
            native_session_id: None,
            ..native
        };
        let value = serde_json::to_value(&web).expect("web variant");
        assert_eq!(value["decoder"], "web");
        assert!(value.get("format").is_none());
        assert!(value.get("nativeSessionId").is_none());
    }

    #[test]
    fn hosts_outside_the_allowlist_are_rejected() {
        assert_eq!(
            rejected("https://evil.example/film.mp4").code,
            ErrorCode::PlaybackRejected
        );
    }

    #[test]
    fn allowlisted_subdomains_and_default_ports_are_accepted() {
        validate_https_url(
            "https://ia801604.us.archive.org/film.mp4",
            "The playback link",
            MEDIA_HOSTS,
        )
        .expect("archive subdomain");
        validate_https_url(
            "https://media.w3.org/2010/05/sintel/trailer.mp4",
            "The playback link",
            MEDIA_HOSTS,
        )
        .expect("w3c sample");
    }
}
