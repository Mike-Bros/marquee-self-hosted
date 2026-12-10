// Host rules and URL checks shared by manifest validation and the bridge. The
// rules are intentionally narrow: HTTPS only, an exact host or an explicit
// subdomain wildcard, an optional port and a path prefix. Encoded dot segments
// and separators are rejected so an upstream path normalizer cannot escape a
// scoped rule.

use std::net::IpAddr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostRule {
    host: String,
    subdomains: bool,
    port: Option<u16>,
    path_prefix: String,
}

impl HostRule {
    pub fn parse(raw: &str) -> Option<Self> {
        let raw = raw.trim();
        let after_scheme = raw.strip_prefix("https://")?;
        if after_scheme.is_empty() {
            return None;
        }
        let subdomains = after_scheme.starts_with("*.");
        let trailing_wildcard = !subdomains && after_scheme.ends_with('*');
        if after_scheme.contains('*') && !subdomains && !trailing_wildcard {
            return None;
        }
        let parse_target = if subdomains {
            let remainder = &after_scheme[2..];
            if remainder.is_empty() || remainder.contains('*') {
                return None;
            }
            format!("https://placeholder.{remainder}")
        } else {
            let authority = after_scheme.strip_suffix('*').unwrap_or(after_scheme);
            if authority.is_empty() {
                return None;
            }
            format!("https://{authority}")
        };
        let url = reqwest::Url::parse(&parse_target).ok()?;
        if url.scheme() != "https" {
            return None;
        }
        if !url.username().is_empty() || url.password().is_some() {
            return None;
        }
        let parsed_host = url.host_str()?.to_ascii_lowercase();
        let host = if subdomains {
            parsed_host.strip_prefix("placeholder.")?.to_string()
        } else {
            parsed_host
        };
        if host.is_empty() || host == "localhost" || is_private_host(&host) {
            return None;
        }
        let path_prefix = normalize_rule_path(url.path())?;
        Some(Self {
            host,
            subdomains,
            port: Some(url.port().unwrap_or(443)),
            path_prefix,
        })
    }

    pub fn host(&self) -> &str {
        &self.host
    }

    pub fn allows(&self, url: &reqwest::Url) -> bool {
        if url.scheme() != "https" {
            return false;
        }
        let Some(host) = url.host_str() else {
            return false;
        };
        let host = host.to_ascii_lowercase();
        let host_matches = if self.subdomains {
            host.len() > self.host.len()
                && host.ends_with(&self.host)
                && host.as_bytes()[host.len() - self.host.len() - 1] == b'.'
        } else {
            host == self.host
        };
        if !host_matches || self.port != url.port_or_known_default() {
            return false;
        }
        let Some(path) = normalize_rule_path(url.path()) else {
            return false;
        };
        path_prefix_matches(&self.path_prefix, &path)
    }
}

/// Validate a stored or extension-supplied URL that the host may open or
/// return. It must be HTTPS, carry no credentials, use the default port and
/// point at a public host.
pub fn public_https_url(raw: &str) -> Option<reqwest::Url> {
    let url = reqwest::Url::parse(raw.trim()).ok()?;
    if url.scheme() != "https" {
        return None;
    }
    if !url.username().is_empty() || url.password().is_some() {
        return None;
    }
    if url.port().is_some() {
        return None;
    }
    let host = url.host_str()?;
    if host.is_empty() || host.eq_ignore_ascii_case("localhost") || is_private_host(host) {
        return None;
    }
    Some(url)
}

pub fn is_private_host(host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    if host == "localhost" || host.ends_with(".localhost") || host.ends_with(".local") {
        return true;
    }
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => {
            ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_unspecified()
        }
        Ok(IpAddr::V6(ip)) => {
            ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_unique_local()
                || ip.is_unicast_link_local()
        }
        Err(_) => false,
    }
}

fn path_prefix_matches(prefix: &str, path: &str) -> bool {
    if prefix == "/" || path == prefix {
        return true;
    }
    if prefix.ends_with('/') {
        return path.starts_with(prefix);
    }
    path.starts_with(prefix) && path.as_bytes().get(prefix.len()) == Some(&b'/')
}

fn normalize_rule_path(raw: &str) -> Option<String> {
    if !raw.starts_with('/') || has_encoded_separator(raw) {
        return None;
    }
    let once = percent_decode_path(raw)?;
    if has_encoded_separator(&once) {
        return None;
    }
    let twice = percent_decode_path(&once).unwrap_or_else(|| once.clone());
    validate_rule_path(&once)?;
    validate_rule_path(&twice)?;
    Some(once)
}

fn has_encoded_separator(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    lower.contains("%2f") || lower.contains("%5c")
}

fn validate_rule_path(path: &str) -> Option<()> {
    if !path.starts_with('/') || path.contains('\0') || path.contains('\\') {
        return None;
    }
    if path
        .split('/')
        .any(|segment| segment == "." || segment == "..")
    {
        return None;
    }
    Some(())
}

fn percent_decode_path(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let high = hex_digit(*bytes.get(index + 1)?)?;
            let low = hex_digit(*bytes.get(index + 2)?)?;
            out.push(high * 16 + low);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn hex_digit(value: u8) -> Option<u8> {
    match value {
        b'0'..=b'9' => Some(value - b'0'),
        b'a'..=b'f' => Some(value - b'a' + 10),
        b'A'..=b'F' => Some(value - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_exact_hosts_and_boundary_paths() {
        let rule = HostRule::parse("https://example.com/api/*").expect("rule");
        assert!(rule.allows(&reqwest::Url::parse("https://example.com/api/1").unwrap()));
        assert!(!rule.allows(&reqwest::Url::parse("https://example.com/api").unwrap()));
        assert!(!rule.allows(&reqwest::Url::parse("https://example.com/apix/1").unwrap()));
        assert!(!rule.allows(&reqwest::Url::parse("http://example.com/api/1").unwrap()));
    }

    #[test]
    fn wildcard_matches_subdomains_only() {
        let rule = HostRule::parse("https://*.example.com").expect("rule");
        assert!(rule.allows(&reqwest::Url::parse("https://a.example.com/x").unwrap()));
        assert!(!rule.allows(&reqwest::Url::parse("https://example.com/x").unwrap()));
        assert!(!rule.allows(&reqwest::Url::parse("https://badexample.com/x").unwrap()));
    }

    #[test]
    fn ports_are_part_of_the_rule() {
        let rule = HostRule::parse("https://example.com:8443/*").expect("rule");
        assert!(rule.allows(&reqwest::Url::parse("https://example.com:8443/a").unwrap()));
        assert!(!rule.allows(&reqwest::Url::parse("https://example.com/a").unwrap()));
    }

    #[test]
    fn encoded_path_escapes_are_rejected() {
        let rule = HostRule::parse("https://example.com/api/*").expect("rule");
        for raw in [
            "https://example.com/api/..%2fadmin",
            "https://example.com/api/%2e%2e/admin",
            "https://example.com/api/%2E%2E/admin",
            "https://example.com/api/%252e%252e/admin",
        ] {
            assert!(!rule.allows(&reqwest::Url::parse(raw).unwrap()), "{raw}");
        }
    }

    #[test]
    fn arbitrary_wildcards_and_private_hosts_are_rejected() {
        assert!(HostRule::parse("*").is_none());
        assert!(HostRule::parse("https://*/x").is_none());
        assert!(HostRule::parse("https://localhost/x").is_none());
        assert!(HostRule::parse("https://192.168.50.2/x").is_none());
        assert!(HostRule::parse("http://example.com/x").is_none());
    }

    #[test]
    fn public_url_rejects_credentials_ports_and_private_hosts() {
        assert!(public_https_url("https://archive.org/details/x").is_some());
        for raw in [
            "http://archive.org/x",
            "https://user:secret@archive.org/x",
            "https://archive.org:8443/x",
            "https://127.0.0.1/x",
            "https://localhost/x",
            "https://192.168.50.4/x",
        ] {
            assert!(public_https_url(raw).is_none(), "{raw}");
        }
    }
}
