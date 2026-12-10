//! Bounded format hints for extension rows.
//!
//! The sniffer reads at most 64 KiB of prefix bytes and returns a closed
//! vocabulary: a known container, a known codec name or nothing. It never
//! carries a raw header string, a path or a URL to the WebView.

use crate::ext::manifest::StreamKind;
use crate::player::{FormatConfidence, PlaybackDecoder, PlaybackFormatHint, PlaybackKind};

/// A hint budget, not a download.
pub const MAX_HINT_PREFIX_BYTES: usize = 64 * 1024;

/// Bytes only. The output is a fixed vocabulary, never raw header text.
pub fn sniff_format(declared: StreamKind, prefix: &[u8]) -> PlaybackFormatHint {
    let container = container_from_magic(prefix).or_else(|| Some(declared_container(declared)));
    let (video_codec, audio_codec) = match container {
        Some("hls") => hls_codecs(prefix),
        Some("mkv") | Some("webm") => matroska_codecs(prefix),
        Some("mp4") => mp4_codecs(prefix),
        _ => (None, None),
    };
    let confidence = if video_codec.is_some() || audio_codec.is_some() {
        FormatConfidence::Known
    } else if container.is_some() {
        FormatConfidence::Declared
    } else {
        FormatConfidence::Unknown
    };
    PlaybackFormatHint {
        container: container.map(str::to_string),
        video_codec,
        audio_codec,
        confidence,
    }
}

/// The one routing rule shared by the plan and the picker.
pub fn decoder_for(kind: PlaybackKind, hint: &PlaybackFormatHint) -> PlaybackDecoder {
    if kind == PlaybackKind::Mkv {
        return PlaybackDecoder::Native;
    }
    if matches!(hint.container.as_deref(), Some("mkv") | Some("mpegts")) {
        return PlaybackDecoder::Native;
    }
    if matches!(hint.video_codec.as_deref(), Some("hevc") | Some("mpeg2")) {
        return PlaybackDecoder::Native;
    }
    if matches!(hint.audio_codec.as_deref(), Some("ac3") | Some("eac3")) {
        return PlaybackDecoder::Native;
    }
    PlaybackDecoder::Web
}

/// Honest kind: a declared MP4 that is really Matroska says MKV. A declared
/// HLS row stays HLS, because its playlist is what the player opens.
pub fn playback_kind_for(declared: StreamKind, hint: &PlaybackFormatHint) -> PlaybackKind {
    match declared {
        StreamKind::Hls => PlaybackKind::Hls,
        StreamKind::Mp4 => match hint.container.as_deref() {
            Some("mkv") => PlaybackKind::Mkv,
            Some("webm") => PlaybackKind::Webm,
            Some("hls") => PlaybackKind::Hls,
            _ => PlaybackKind::Mp4,
        },
    }
}

/// A BOM and leading blank lines are legal before the first HLS tag.
pub fn playlist_prefix(prefix: &[u8]) -> bool {
    let body = prefix.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(prefix);
    let body = body
        .iter()
        .position(|byte| !byte.is_ascii_whitespace())
        .map(|index| &body[index..])
        .unwrap_or(body);
    body.starts_with(b"#EXTM3U")
}

fn declared_container(declared: StreamKind) -> &'static str {
    match declared {
        StreamKind::Mp4 => "mp4",
        StreamKind::Hls => "hls",
    }
}

fn container_from_magic(prefix: &[u8]) -> Option<&'static str> {
    if prefix.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        return Some(match ebml_doctype(prefix) {
            Some("webm") => "webm",
            _ => "mkv",
        });
    }
    if prefix.len() >= 8 && &prefix[4..8] == b"ftyp" {
        return Some("mp4");
    }
    if prefix.first() == Some(&0x47) && (prefix.len() < 189 || prefix.get(188) == Some(&0x47)) {
        return Some("mpegts");
    }
    if playlist_prefix(prefix) {
        return Some("hls");
    }
    None
}

/// The EBML DocType tells WebM and Matroska apart. Both are Matroska at the
/// byte level; an unreadable doctype stays MKV, which is the superset.
fn ebml_doctype(prefix: &[u8]) -> Option<&'static str> {
    let index = prefix.windows(2).position(|pair| pair == [0x42, 0x82])?;
    let rest = &prefix[index + 2..];
    let (length, header) = read_vint(rest)?;
    let value = rest.get(header..header + length)?;
    if value.starts_with(b"webm") {
        Some("webm")
    } else if value.starts_with(b"matroska") {
        Some("mkv")
    } else {
        None
    }
}

fn read_vint(bytes: &[u8]) -> Option<(usize, usize)> {
    let first = *bytes.first()?;
    if first == 0 {
        return None;
    }
    let length = (first.leading_zeros() as usize) + 1;
    if length > 8 || bytes.len() < length {
        return None;
    }
    let mut value = (first as usize) & ((1 << (8 - length)) - 1);
    for byte in &bytes[1..length] {
        value = (value << 8) | (*byte as usize);
    }
    Some((value, length))
}

fn hls_codecs(prefix: &[u8]) -> (Option<String>, Option<String>) {
    let text = String::from_utf8_lossy(prefix);
    let mut video = None;
    let mut audio = None;
    for line in text.lines() {
        let line = line.trim();
        if !line.starts_with("#EXT-X-STREAM-INF") && !line.starts_with("#EXT-X-MEDIA") {
            continue;
        }
        let Some(codecs) = attribute(line, "CODECS") else {
            continue;
        };
        for codec in codecs.split(',') {
            let codec = codec.trim().trim_matches('"');
            if video.is_none() {
                video = map_video_codec(codec).map(str::to_string);
            }
            if audio.is_none() {
                audio = map_audio_codec(codec).map(str::to_string);
            }
        }
    }
    (video, audio)
}

fn attribute<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let key = format!("{name}=");
    let start = line.find(&key)? + key.len();
    let rest = &line[start..];
    if let Some(quoted) = rest.strip_prefix('"') {
        let end = quoted.find('"')?;
        Some(&quoted[..end])
    } else {
        let end = rest.find(',').unwrap_or(rest.len());
        Some(rest[..end].trim())
    }
}

fn matroska_codecs(prefix: &[u8]) -> (Option<String>, Option<String>) {
    const VIDEO: &[(&[u8], &str)] = &[
        (b"V_MPEGH/ISO/HEVC", "hevc"),
        (b"V_MPEG2", "mpeg2"),
        (b"V_MPEG4/ISO/AVC", "h264"),
        (b"V_VP9", "vp9"),
        (b"V_AV1", "av1"),
    ];
    const AUDIO: &[(&[u8], &str)] = &[
        (b"A_EAC3", "eac3"),
        (b"A_AC3", "ac3"),
        (b"A_AAC", "aac"),
        (b"A_OPUS", "opus"),
        (b"A_FLAC", "flac"),
    ];
    (first_needle(prefix, VIDEO), first_needle(prefix, AUDIO))
}

fn mp4_codecs(prefix: &[u8]) -> (Option<String>, Option<String>) {
    const VIDEO: &[(&[u8], &str)] = &[
        (b"hvc1", "hevc"),
        (b"hev1", "hevc"),
        (b"avc1", "h264"),
        (b"avc3", "h264"),
        (b"vp09", "vp9"),
        (b"av01", "av1"),
        (b"mp2v", "mpeg2"),
    ];
    const AUDIO: &[(&[u8], &str)] = &[
        (b"ec-3", "eac3"),
        (b"ac-3", "ac3"),
        (b"mp4a", "aac"),
        (b"Opus", "opus"),
        (b"fLaC", "flac"),
    ];
    (first_needle(prefix, VIDEO), first_needle(prefix, AUDIO))
}

fn first_needle(prefix: &[u8], table: &[(&[u8], &str)]) -> Option<String> {
    table
        .iter()
        .find(|(needle, _)| contains(prefix, needle))
        .map(|(_, name)| (*name).to_string())
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack.len() >= needle.len()
        && haystack
            .windows(needle.len())
            .any(|window| window == needle)
}

fn map_video_codec(raw: &str) -> Option<&'static str> {
    let raw = raw.trim().to_ascii_lowercase();
    if raw.starts_with("avc1") || raw.starts_with("avc3") {
        Some("h264")
    } else if raw.starts_with("hvc1") || raw.starts_with("hev1") {
        Some("hevc")
    } else if raw.starts_with("vp09") || raw == "vp9" {
        Some("vp9")
    } else if raw.starts_with("av01") {
        Some("av1")
    } else if raw.starts_with("mp2v") || raw.starts_with("mpg2") {
        Some("mpeg2")
    } else {
        None
    }
}

fn map_audio_codec(raw: &str) -> Option<&'static str> {
    let raw = raw.trim().to_ascii_lowercase();
    if raw.starts_with("mp4a") {
        Some("aac")
    } else if raw.starts_with("opus") {
        Some("opus")
    } else if raw.starts_with("ac-3") {
        Some("ac3")
    } else if raw.starts_with("ec-3") {
        Some("eac3")
    } else if raw.starts_with("flac") {
        Some("flac")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hint(container: &str, video: Option<&str>, audio: Option<&str>) -> PlaybackFormatHint {
        PlaybackFormatHint {
            container: Some(container.to_string()),
            video_codec: video.map(str::to_string),
            audio_codec: audio.map(str::to_string),
            confidence: FormatConfidence::Known,
        }
    }

    #[test]
    fn decoder_routes_formats_the_webview_cannot_decode() {
        assert_eq!(
            decoder_for(PlaybackKind::Mkv, &hint("mkv", Some("h264"), Some("aac"))),
            PlaybackDecoder::Native
        );
        assert_eq!(
            decoder_for(PlaybackKind::Hls, &hint("hls", Some("h264"), Some("aac"))),
            PlaybackDecoder::Web
        );
        assert_eq!(
            decoder_for(PlaybackKind::Hls, &hint("hls", Some("hevc"), None)),
            PlaybackDecoder::Native
        );
        assert_eq!(
            decoder_for(PlaybackKind::Hls, &hint("hls", None, Some("ac3"))),
            PlaybackDecoder::Native
        );
        assert_eq!(
            decoder_for(PlaybackKind::Mp4, &hint("mp4", Some("hevc"), None)),
            PlaybackDecoder::Native
        );
        assert_eq!(
            decoder_for(PlaybackKind::Mp4, &hint("mp4", Some("mpeg2"), None)),
            PlaybackDecoder::Native
        );
        assert_eq!(
            decoder_for(PlaybackKind::Mp4, &hint("mp4", None, Some("eac3"))),
            PlaybackDecoder::Native
        );
        assert_eq!(
            decoder_for(PlaybackKind::Mp4, &hint("mp4", Some("h264"), Some("aac"))),
            PlaybackDecoder::Web
        );
        assert_eq!(
            decoder_for(PlaybackKind::Hls, &PlaybackFormatHint::default()),
            PlaybackDecoder::Web
        );
        assert_eq!(
            decoder_for(PlaybackKind::Mp4, &hint("mpegts", None, None)),
            PlaybackDecoder::Native
        );
    }

    #[test]
    fn playback_kind_prefers_the_container_the_bytes_show() {
        let ebml = hint("mkv", None, None);
        assert_eq!(playback_kind_for(StreamKind::Mp4, &ebml), PlaybackKind::Mkv);
        assert_eq!(
            playback_kind_for(StreamKind::Hls, &ebml),
            PlaybackKind::Hls,
            "a declared HLS row keeps the playlist it opens"
        );
        assert_eq!(
            playback_kind_for(StreamKind::Mp4, &hint("webm", None, None)),
            PlaybackKind::Webm
        );
        assert_eq!(
            playback_kind_for(StreamKind::Mp4, &hint("hls", None, None)),
            PlaybackKind::Hls
        );
        assert_eq!(
            playback_kind_for(StreamKind::Mp4, &hint("mp4", Some("h264"), Some("aac"))),
            PlaybackKind::Mp4
        );
    }

    #[test]
    fn sniff_reads_matroska_codec_ids() {
        let mut bytes = vec![0x1A, 0x45, 0xDF, 0xA3];
        bytes.extend_from_slice(b"\x42\x82\x88matroska");
        bytes.extend_from_slice(b"V_MPEGH/ISO/HEVC");
        bytes.extend_from_slice(b"A_AC3");
        let sniffed = sniff_format(StreamKind::Mp4, &bytes);
        assert_eq!(sniffed.container.as_deref(), Some("mkv"));
        assert_eq!(sniffed.video_codec.as_deref(), Some("hevc"));
        assert_eq!(sniffed.audio_codec.as_deref(), Some("ac3"));
        assert_eq!(sniffed.confidence, FormatConfidence::Known);
        assert_eq!(
            decoder_for(playback_kind_for(StreamKind::Mp4, &sniffed), &sniffed),
            PlaybackDecoder::Native
        );
    }

    #[test]
    fn sniff_reads_mp4_sample_entries() {
        let mut bytes = vec![0x00, 0x00, 0x00, 0x18];
        bytes.extend_from_slice(b"ftypisom");
        bytes.extend_from_slice(b"stsdavc1mp4a");
        let sniffed = sniff_format(StreamKind::Mp4, &bytes);
        assert_eq!(sniffed.container.as_deref(), Some("mp4"));
        assert_eq!(sniffed.video_codec.as_deref(), Some("h264"));
        assert_eq!(sniffed.audio_codec.as_deref(), Some("aac"));
        assert_eq!(sniffed.confidence, FormatConfidence::Known);
    }

    #[test]
    fn sniff_reads_hls_master_codecs() {
        let playlist =
            b"#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1,CODECS=\"hev1.1.6.L93.B0,ac-3\"\n720.m3u8\n";
        let sniffed = sniff_format(StreamKind::Mp4, playlist);
        assert_eq!(sniffed.container.as_deref(), Some("hls"));
        assert_eq!(sniffed.video_codec.as_deref(), Some("hevc"));
        assert_eq!(sniffed.audio_codec.as_deref(), Some("ac3"));
        assert_eq!(sniffed.confidence, FormatConfidence::Known);
    }

    #[test]
    fn sniff_empty_bytes_keep_the_declared_container() {
        let sniffed = sniff_format(StreamKind::Hls, &[]);
        assert_eq!(sniffed.container.as_deref(), Some("hls"));
        assert_eq!(sniffed.confidence, FormatConfidence::Declared);
        assert_eq!(
            decoder_for(playback_kind_for(StreamKind::Hls, &sniffed), &sniffed),
            PlaybackDecoder::Web
        );
        let sniffed = sniff_format(StreamKind::Mp4, &[]);
        assert_eq!(sniffed.container.as_deref(), Some("mp4"));
        assert_eq!(sniffed.confidence, FormatConfidence::Declared);
    }

    #[test]
    fn sniff_never_returns_raw_header_text() {
        let mut bytes = vec![0x1A, 0x45, 0xDF, 0xA3];
        bytes.extend_from_slice(&[0x01; 16]);
        bytes.extend_from_slice("V_CODEC\u{1}\u{2}secret/path".as_bytes());
        bytes.extend_from_slice(&[0xFF; 200]);
        let sniffed = sniff_format(StreamKind::Mp4, &bytes);
        let rendered = format!(
            "{:?}{:?}{:?}",
            sniffed.container, sniffed.video_codec, sniffed.audio_codec
        );
        assert!(!rendered.contains("secret"));
        assert!(!rendered.contains("path"));
        assert!(!rendered.contains('\u{1}'));
    }

    #[test]
    fn sniff_reads_mpegts_and_webm_magic() {
        let mut ts = vec![0u8; 400];
        ts[0] = 0x47;
        ts[188] = 0x47;
        ts[376] = 0x47;
        assert_eq!(
            sniff_format(StreamKind::Mp4, &ts).container.as_deref(),
            Some("mpegts")
        );
        let mut webm = vec![0x1A, 0x45, 0xDF, 0xA3];
        webm.extend_from_slice(b"\x42\x82\x84webm");
        webm.extend_from_slice(b"V_VP9");
        let sniffed = sniff_format(StreamKind::Mp4, &webm);
        assert_eq!(sniffed.container.as_deref(), Some("webm"));
        assert_eq!(sniffed.video_codec.as_deref(), Some("vp9"));
    }

    #[test]
    fn playlist_prefix_tolerates_a_bom_and_blank_lines() {
        assert!(playlist_prefix(b"#EXTM3U\n"));
        assert!(playlist_prefix(b"\xEF\xBB\xBF\n  #EXTM3U\n"));
        assert!(!playlist_prefix(b"<!doctype html>"));
        assert!(!playlist_prefix(b""));
    }
}
