pub use crate::media_server_url::NormalizedServerUrl;

use crate::error::{AppError, AppResult};

/// Normalize a user-entered Plex address. Plex uses the same origin policy as
/// Jellyfin: HTTPS for public hosts, a bare address defaults to HTTP and needs
/// the explicit private-network grant, and credentials never belong in it.
pub fn normalize_plex_url(value: &str, allow_private: bool) -> AppResult<NormalizedServerUrl> {
    crate::media_server_url::normalize_media_server_url(
        value,
        allow_private,
        "Plex",
        "http://192.168.50.20:32400",
    )
}

/// A Plex token is pasted from the Plex web app. Keep the check narrow: no
/// whitespace, no control characters and a bounded size. Length varies by Plex
/// version, so a short token is not rejected on shape alone.
pub fn validate_plex_token(value: &str) -> AppResult<String> {
    let token = value.trim();
    if token.is_empty() {
        return Err(AppError::media_server_invalid("Enter the Plex token."));
    }
    if token.len() > 4096 {
        return Err(AppError::media_server_invalid(
            "That Plex token is too long.",
        ));
    }
    if token
        .chars()
        .any(|character| character.is_whitespace() || character.is_control())
    {
        return Err(AppError::media_server_invalid(
            "A Plex token cannot contain spaces or control characters.",
        ));
    }
    if !token.is_ascii() {
        return Err(AppError::media_server_invalid(
            "A Plex token uses ASCII characters only.",
        ));
    }
    if token.contains('@') || token.contains('?') || token.contains('#') {
        return Err(AppError::media_server_invalid(
            "Paste only the token value, not a full web address.",
        ));
    }
    Ok(token.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;

    fn code(value: &str, allow_private: bool) -> ErrorCode {
        normalize_plex_url(value, allow_private)
            .expect_err("rejected")
            .code
    }

    #[test]
    fn normalizes_plex_origins_and_keeps_a_proxy_path() {
        let normalized =
            normalize_plex_url("  http://192.168.50.20:32400/plex/  ", true).expect("lan plex");
        assert_eq!(normalized.display, "http://192.168.50.20:32400/plex");
        assert!(normalized.is_private);
        assert!(normalized.insecure_http);

        let public = normalize_plex_url("https://plex.example.com", false).expect("public");
        assert_eq!(public.display, "https://plex.example.com");
        assert!(!public.is_private);
    }

    #[test]
    fn plex_lan_needs_a_grant_and_public_http_is_rejected() {
        for host in [
            "http://192.168.50.20:32400",
            "http://10.50.0.8:32400",
            "http://localhost:32400",
            "http://plex.lan:32400",
            "http://living-room:32400",
        ] {
            assert_eq!(code(host, false), ErrorCode::MediaServerDenied, "{host}");
            assert!(normalize_plex_url(host, true).is_ok(), "{host}");
        }
        assert_eq!(
            code("http://plex.example.com:32400", false),
            ErrorCode::MediaServerInvalid
        );
    }

    #[test]
    fn plex_rejects_credentials_query_and_fragments() {
        assert_eq!(
            code("https://user:secret@plex.example.com", false),
            ErrorCode::MediaServerInvalid
        );
        assert_eq!(
            code("https://plex.example.com/?X-Plex-Token=secret", false),
            ErrorCode::MediaServerInvalid
        );
        assert_eq!(
            code("https://plex.example.com/#token", false),
            ErrorCode::MediaServerInvalid
        );
        assert_eq!(
            code("http://plex.example.com:32400", false),
            ErrorCode::MediaServerInvalid
        );
    }

    #[test]
    fn tokens_are_trimmed_and_bounded_without_echoing_the_value() {
        assert_eq!(
            validate_plex_token("  abc123def456  ").expect("token"),
            "abc123def456"
        );
        for bad in [
            "", "   ", "abc def", "abc\n123", "abc@def", "abc?def", "tökén",
        ] {
            let error = validate_plex_token(bad).expect_err(bad);
            assert_eq!(error.code, ErrorCode::MediaServerInvalid);
            if !bad.trim().is_empty() {
                assert!(!error.message.contains(bad.trim()));
            }
        }
        let error = validate_plex_token(&"a".repeat(4097)).expect_err("long");
        assert!(!error.message.contains("aaaa"));
    }
}
