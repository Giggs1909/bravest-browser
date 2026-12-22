//! URL rewriting for HTTPS-Only mode.

use std::net::IpAddr;

/// Host out of an authority, dropping userinfo, port and IPv6 brackets.
fn host_of(authority: &str) -> &str {
    let host = authority.rsplit('@').next().unwrap_or(authority);
    if let Some(rest) = host.strip_prefix('[') {
        return rest.split(']').next().unwrap_or(rest);
    }
    host.split(':').next().unwrap_or(host)
}

/// Hosts that must never be rewritten to https: loopback, private ranges,
/// link-local and onion services, where no certificate can exist.
fn exempt(host: &str) -> bool {
    let h = host;
    if h.eq_ignore_ascii_case("localhost")
        || h.eq_ignore_ascii_case("::1")
        || h.ends_with(".local")
        || h.ends_with(".onion")
    {
        return true;
    }
    let Ok(ip) = h.parse::<IpAddr>() else {
        return false;
    };
    match ip {
        IpAddr::V4(v4) => v4.is_loopback() || v4.is_private() || v4.is_link_local(),
        IpAddr::V6(v6) => v6.is_loopback(),
    }
}

/// Rewrite a plain-http URL to https, or `None` when the URL is already https,
/// is not http at all, or points at a host that cannot serve a certificate.
pub fn https_upgrade(url: &str) -> Option<String> {
    let Some(head) = url.get(..7) else {
        return None;
    };
    if !head.eq_ignore_ascii_case("http://") {
        return None;
    }
    let rest = &url[7..];
    let host_end = rest
        .find(|c| c == '/' || c == '?' || c == '#')
        .unwrap_or(rest.len());
    // Drop userinfo then port; only the host decides the exemption.
    let authority = &rest[..host_end];
    let host = host_of(authority);
    if host.is_empty() || exempt(host) {
        return None;
    }
    Some(format!("https://{rest}"))
}

#[cfg(test)]
mod tests {
    use super::https_upgrade;

    #[test]
    fn upgrades_plain_http() {
        assert_eq!(
            https_upgrade("http://example.com/a?b=c#d").as_deref(),
            Some("https://example.com/a?b=c#d")
        );
        assert_eq!(
            https_upgrade("HTTP://Example.com").as_deref(),
            Some("https://Example.com")
        );
    }

    #[test]
    fn leaves_https_and_other_schemes_alone() {
        assert_eq!(https_upgrade("https://example.com"), None);
        assert_eq!(https_upgrade("about:blank"), None);
        assert_eq!(https_upgrade("file:///C:/x"), None);
        assert_eq!(https_upgrade("http"), None);
        assert_eq!(https_upgrade(""), None);
    }

    #[test]
    fn exempts_hosts_without_certificates() {
        for url in [
            "http://localhost:8080/x",
            "http://127.0.0.1/",
            "http://[::1]:3000/",
            "http://192.168.1.1/",
            "http://10.0.0.5/",
            "http://172.16.4.4/",
            "http://169.254.1.1/",
            "http://printer.local/",
            "http://abcdef.onion/",
        ] {
            assert_eq!(https_upgrade(url), None, "{url} must not be upgraded");
        }
        // A public name that merely looks numeric still upgrades.
        assert_eq!(
            https_upgrade("http://8.8.8.8/").as_deref(),
            Some("https://8.8.8.8/")
        );
    }

    #[test]
    fn userinfo_and_port_do_not_hide_the_host() {
        assert_eq!(
            https_upgrade("http://user:pw@example.com:80/x").as_deref(),
            Some("https://user:pw@example.com:80/x")
        );
        assert_eq!(https_upgrade("http://user@127.0.0.1/x"), None);
    }
}
