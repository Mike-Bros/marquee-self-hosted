use std::net::IpAddr;

use url::Url;

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone)]
pub struct NormalizedServerUrl {
    pub url: Url,
    /// Base URL without a trailing slash, safe to store and display.
    pub display: String,
    pub is_private: bool,
    pub insecure_http: bool,
}

/// Normalize a user-entered media server address.
///
/// A bare host gets `http://`, which is only accepted for an explicitly
/// granted private or LAN address. Public hosts need `https`. Credentials,
/// query strings, fragments and control characters are rejected because they
/// are never meaningful in a server origin and can leak a token into a URL.
pub fn normalize_media_server_url(
    value: &str,
    allow_private: bool,
    service: &str,
    example: &str,
) -> AppResult<NormalizedServerUrl> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(AppError::media_server_invalid(format!(
            "Enter the {service} server address."
        )));
    }
    if trimmed.len() > 2048 {
        return Err(AppError::media_server_invalid(
            "That server address is too long.",
        ));
    }
    if trimmed
        .chars()
        .any(|character| character.is_control() || character.is_whitespace())
    {
        return Err(AppError::media_server_invalid(
            "A server address cannot contain spaces or control characters.",
        ));
    }
    if trimmed.starts_with("//") {
        return Err(AppError::media_server_invalid(format!(
            "Enter a full server address, for example {example}."
        )));
    }
    if trimmed.contains('?') || trimmed.contains('#') {
        return Err(AppError::media_server_invalid(
            "Remove the query string or fragment from the server address.",
        ));
    }
    if trimmed.contains('@') {
        return Err(AppError::media_server_invalid(
            "Do not put a username or token in the server address.",
        ));
    }

    let candidate = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("http://{trimmed}")
    };

    let mut url = Url::parse(&candidate).map_err(|_| {
        AppError::media_server_invalid(format!(
            "That server address is not valid. Use a host such as {example}."
        ))
    })?;

    if url.scheme() != "http" && url.scheme() != "https" {
        return Err(AppError::media_server_invalid(format!(
            "{service} servers must use http or https."
        )));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(AppError::media_server_invalid(
            "Remove the username and password from the server address.",
        ));
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err(AppError::media_server_invalid(
            "Remove the query string or fragment from the server address.",
        ));
    }
    let Some(host) = url.host_str().map(str::to_ascii_lowercase) else {
        return Err(AppError::media_server_invalid(
            "The server address needs a host.",
        ));
    };
    if host.is_empty() {
        return Err(AppError::media_server_invalid(
            "The server address needs a host.",
        ));
    }

    let private = is_private_host(&host);
    if private && !allow_private {
        return Err(AppError::media_server_denied(
            "Marquee needs your permission before it contacts a private network address. Grant LAN access in Settings and try again.",
        ));
    }
    if !private && url.scheme() == "http" {
        return Err(AppError::media_server_invalid(
            "Use https for a server outside your local network.",
        ));
    }

    // Keep a reverse-proxy path prefix, but strip trailing slashes so the
    // stored display value and joined endpoints are stable.
    let path = url.path().trim_end_matches('/').to_string();
    url.set_path(if path.is_empty() { "/" } else { &path });
    url.set_query(None);
    url.set_fragment(None);

    let display = url.as_str().trim_end_matches('/').to_string();
    let insecure_http = url.scheme() == "http";
    Ok(NormalizedServerUrl {
        url,
        display,
        is_private: private,
        insecure_http,
    })
}

/// True for loopback, RFC 1918, link-local, CGNAT, documentation, multicast
/// and local DNS names. Marquee does not resolve DNS here; the string policy
/// stops a literal private address and the common LAN name shapes before any
/// request is sent. Public DNS names remain allowed.
pub fn is_private_host(host: &str) -> bool {
    let value = host.trim().trim_end_matches('.').to_ascii_lowercase();
    if value.is_empty() {
        return true;
    }
    if let Ok(address) = value.parse::<IpAddr>() {
        return is_private_ip(address);
    }
    if value == "localhost" || value.ends_with(".localhost") {
        return true;
    }
    if !value.contains('.') {
        return true;
    }
    [
        ".local",
        ".lan",
        ".internal",
        ".localdomain",
        ".home.arpa",
        ".home",
        ".intranet",
        ".plex.direct",
    ]
    .iter()
    .any(|suffix| value.ends_with(suffix))
}

fn is_private_ip(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(ip) => {
            let octets = ip.octets();
            ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_unspecified()
                || ip.is_multicast()
                || ip.is_broadcast()
                || octets[0] == 0
                || octets[0] >= 240
                || (octets[0] == 100 && (64..=127).contains(&octets[1]))
                || (octets[0] == 192 && octets[1] == 0 && octets[2] == 0)
                || (octets[0] == 198 && (octets[1] == 18 || octets[1] == 19))
                || (octets[0] == 198 && octets[1] == 51 && octets[2] == 100)
                || (octets[0] == 203 && octets[1] == 0 && octets[2] == 113)
        }
        IpAddr::V6(ip) => {
            let segments = ip.segments();
            ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_multicast()
                || (segments[0] & 0xfe00) == 0xfc00
                || (segments[0] & 0xffc0) == 0xfe80
                || (segments[0] == 0x2001 && segments[1] == 0x0db8)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;

    fn jellyfin(value: &str, allow_private: bool) -> AppResult<NormalizedServerUrl> {
        normalize_media_server_url(
            value,
            allow_private,
            "Jellyfin",
            "http://192.168.50.20:8096",
        )
    }

    fn code(value: &str, allow_private: bool) -> ErrorCode {
        jellyfin(value, allow_private).expect_err("rejected").code
    }

    #[test]
    fn normalizes_names_and_paths() {
        let normalized =
            jellyfin("  https://Media.Example.com/jellyfin/  ", false).expect("public https");
        assert_eq!(normalized.display, "https://media.example.com/jellyfin");
        assert!(!normalized.is_private);
        assert!(!normalized.insecure_http);

        let bare = jellyfin("192.168.50.20:8096/", true).expect("lan");
        assert_eq!(bare.display, "http://192.168.50.20:8096");
        assert!(bare.is_private);
        assert!(bare.insecure_http);
    }

    #[test]
    fn rejects_schemes_credentials_and_url_weirdness() {
        assert_eq!(
            code("ftp://media.example.com", false),
            ErrorCode::MediaServerInvalid
        );
        assert_eq!(
            code("https://user:secret@media.example.com", false),
            ErrorCode::MediaServerInvalid
        );
        assert_eq!(
            code("https://media.example.com/?api_key=secret", false),
            ErrorCode::MediaServerInvalid
        );
        assert_eq!(
            code("https://media.example.com/#token", false),
            ErrorCode::MediaServerInvalid
        );
        assert_eq!(
            code("https://media example.com", false),
            ErrorCode::MediaServerInvalid
        );
        assert_eq!(
            code("http://media.example.com", false),
            ErrorCode::MediaServerInvalid
        );
    }

    #[test]
    fn private_lan_requires_an_explicit_grant() {
        for host in [
            "http://192.168.50.20:8096",
            "http://10.50.0.4:8096",
            "http://localhost:8096",
            "http://jellyfin.local:8096",
            "http://living-room:8096",
            "http://[fe80::1]:8096",
        ] {
            assert_eq!(code(host, false), ErrorCode::MediaServerDenied, "{host}");
            assert!(
                jellyfin(host, true).is_ok(),
                "{host} should pass with a grant"
            );
        }
    }

    #[test]
    fn public_addresses_are_not_treated_as_lan() {
        for host in ["media.example.com", "8.8.8.8", "2001:4860:4860::8888"] {
            assert!(!is_private_host(host), "{host}");
        }
        assert!(is_private_host("10.50.2.3"));
        assert!(is_private_host("127.0.0.1"));
        assert!(is_private_host("169.254.1.1"));
        assert!(is_private_host("jellyfin.lan"));
        assert!(is_private_host("nas"));
        assert!(is_private_host("192-168-1-20.abcdef.plex.direct"));
    }

    #[test]
    fn plex_direct_names_need_a_lan_grant() {
        let host = "https://192-168-1-20.abcdef.plex.direct:32400";
        assert_eq!(code(host, false), ErrorCode::MediaServerDenied);
        assert!(jellyfin(host, true).is_ok());
    }
}
