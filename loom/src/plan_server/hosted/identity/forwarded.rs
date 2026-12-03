use std::net::SocketAddr;

use tungstenite::http::uri::Authority;
use url::Url;

use crate::plan_server::hosted::config::IpNet;
use crate::web_server::http::RequestHead;

pub(super) fn trusted_peer(nets: &[IpNet], peer: SocketAddr) -> bool {
    let ip = peer.ip().to_canonical();
    nets.is_empty() || nets.iter().any(|net| net.contains(ip))
}

fn first_forwarded<'a>(head: &'a RequestHead, name: &str) -> Option<&'a str> {
    head.header(name)?
        .split(',')
        .next()
        .map(|s| s.trim_matches(' '))
}

fn parse_origin(scheme: &str, host: &str) -> Option<(Authority, Url)> {
    if !matches!(scheme, "http" | "https")
        || host.is_empty()
        || host.contains(['@', '/', '\\', '?', '#', '%', ','])
        || host.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return None;
    }
    let authority = host.parse::<Authority>().ok()?;
    if authority.host().is_empty() || host.ends_with(':') {
        return None;
    }
    let url = Url::parse(&format!("{scheme}://{host}")).ok()?;
    Some((authority, url))
}

pub(super) fn public_origin(
    pin: Option<&Url>,
    head: &RequestHead,
    trusted: bool,
) -> Option<String> {
    if let Some(pin) = pin {
        return Some(pin.origin().ascii_serialization());
    }
    if trusted {
        if let (Some(scheme), Some(host)) = (
            first_forwarded(head, "x-forwarded-proto"),
            first_forwarded(head, "x-forwarded-host"),
        ) {
            if let Some((_, url)) = parse_origin(scheme, host) {
                return Some(url.origin().ascii_serialization());
            }
        }
    }
    let (_, url) = parse_origin("http", head.host.as_deref()?)?;
    Some(url.origin().ascii_serialization())
}

pub(super) fn host_allowed(pin: Option<&Url>, head: &RequestHead, trusted: bool) -> bool {
    let Some(pin) = pin else { return true };
    let forwarded = trusted
        .then(|| first_forwarded(head, "x-forwarded-host"))
        .flatten();
    let Some(host) = forwarded.or(head.host.as_deref()) else {
        return false;
    };
    let Some((authority, url)) = parse_origin(pin.scheme(), host) else {
        return false;
    };
    // URL parsing also rewrites abbreviated IPv4 names. Only case and the
    // scheme's default port are interchangeable for a pinned authority.
    pin.host_str()
        .is_some_and(|p| p.eq_ignore_ascii_case(authority.host()))
        && url.port_or_known_default() == pin.port_or_known_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn head(proto: &str, host: &str) -> RequestHead {
        RequestHead {
            method: "GET".into(),
            path: "/".into(),
            query: None,
            upgrade_websocket: false,
            origin: None,
            host: Some("internal:80".into()),
            cookie: None,
            content_type: None,
            content_length: None,
            csrf_token: None,
            headers: vec![
                ("x-forwarded-proto".into(), proto.into()),
                ("x-forwarded-host".into(), host.into()),
            ],
        }
    }

    #[test]
    fn test_trusted_peer_normalizes_ipv4_mapped_address() {
        let nets = ["10.0.0.0/8".parse().unwrap()];
        assert!(trusted_peer(&nets, "[::ffff:10.1.2.3]:80".parse().unwrap()));
        assert!(!trusted_peer(&nets, "127.0.0.1:80".parse().unwrap()));
        assert!(trusted_peer(&[], "[::1]:80".parse().unwrap()));
    }

    #[test]
    fn test_public_origin_follows_trusted_proxy_chain() {
        let request = head("https, http", "Outer.example:9443, inner");
        let external = "https://outer.example:9443";
        assert_eq!(
            public_origin(None, &request, true).as_deref(),
            Some(external)
        );
        assert_eq!(
            public_origin(None, &request, false).as_deref(),
            Some("http://internal")
        );
        let pin = Url::parse("https://pinned.example/").unwrap();
        assert_eq!(
            public_origin(Some(&pin), &request, true).as_deref(),
            Some("https://pinned.example")
        );
    }

    #[test]
    fn test_public_origin_rejects_malformed_forwarded_values() {
        for host in [
            "a@b", "b/path", "b?q", "a\\b", "b#frag", "a\nb", ":1", "x:65536",
        ] {
            assert_eq!(
                public_origin(None, &head("https", host), true).as_deref(),
                Some("http://internal")
            );
        }
        assert_eq!(
            public_origin(None, &head("ftp", "external"), true).as_deref(),
            Some("http://internal")
        );
    }

    #[test]
    fn test_pinned_host_requires_matching_authority() {
        let pin = Url::parse("https://outside").unwrap();
        let request = head("https", "OUTSIDE:443");
        assert!(host_allowed(Some(&pin), &request, true));
        assert!(!host_allowed(Some(&pin), &request, false));
        assert!(!host_allowed(
            Some(&pin),
            &head("https", "outside:80"),
            true
        ));
        assert!(!host_allowed(
            Some(&pin),
            &head("https", "outside/path"),
            true
        ));
        let v6 = Url::parse("http://[::1]:81").unwrap();
        assert!(host_allowed(Some(&v6), &head("http", "[::1]:81"), true));
    }
}
