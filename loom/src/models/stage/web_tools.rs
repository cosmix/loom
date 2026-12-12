//! Opt-in grammar and egress coverage for `NetworkConfig::web_tools`, the
//! tools that run in Claude Code's own process outside the Bash sandbox.

use super::NetworkConfig;

const SEARCH_ENTRY: &str = "WebSearch";
const MAX_HOST_BYTES: usize = 253;
const MAX_LABEL_BYTES: usize = 63;

impl NetworkConfig {
    /// Whether the plan opted in to `WebSearch`.
    pub fn web_search_enabled(&self) -> bool {
        self.web_tools.iter().any(|entry| entry == SEARCH_ENTRY)
    }

    /// Hosts of the valid `WebFetch` entries that the domain grant covers, in
    /// list order and without duplicates.
    pub fn web_fetch_hosts(&self) -> Vec<&str> {
        let mut hosts = Vec::new();
        for host in self.web_tools.iter().filter_map(|entry| fetch_host(entry)) {
            if self.covers(host) && !hosts.contains(&host) {
                hosts.push(host);
            }
        }
        hosts
    }

    /// One message per `web_tools` entry that is malformed or names a host
    /// outside the domain grant, in list order.
    pub fn web_tool_errors(&self) -> Vec<String> {
        self.web_tools
            .iter()
            .filter_map(|entry| self.web_tool_error(entry))
            .collect()
    }

    fn web_tool_error(&self, entry: &str) -> Option<String> {
        if entry == SEARCH_ENTRY {
            return None;
        }
        let Some(host) = fetch_host(entry) else {
            return Some(format!(
                "web_tools entry '{entry}' is not valid; use WebSearch or \
                 WebFetch(domain:<host>) with a lower-case DNS name or *.<name>"
            ));
        };
        if self.covers(host) {
            return None;
        }
        Some(format!(
            "web_tools entry '{entry}' names a host outside sandbox.network.allowed_domains \
             and additional_domains; Claude Code adds a WebFetch domain rule to the sandbox's \
             allowed hosts, so it must not widen them"
        ))
    }

    fn covers(&self, host: &str) -> bool {
        self.allowed_domains
            .iter()
            .chain(&self.additional_domains)
            .any(|domain| domain_covers(domain.trim(), host))
    }
}

/// `host` is already lower-case (the grammar admits nothing else), so ignoring
/// ASCII case here is the same as lower-casing `domain`.
fn domain_covers(domain: &str, host: &str) -> bool {
    if domain == "*" || domain.eq_ignore_ascii_case(host) {
        return true;
    }
    let Some(suffix) = domain.strip_prefix("*.") else {
        return false;
    };
    let base = host.strip_prefix("*.").unwrap_or(host).as_bytes();
    // The byte before the suffix must be a dot, so `*.rs` covers neither `rs`
    // nor `xrs`.
    base.len().checked_sub(suffix.len() + 1).is_some_and(|dot| {
        base[dot] == b'.' && base[dot + 1..].eq_ignore_ascii_case(suffix.as_bytes())
    })
}

fn fetch_host(entry: &str) -> Option<&str> {
    entry
        .strip_prefix("WebFetch(domain:")?
        .strip_suffix(')')
        .filter(|host| is_valid_host(host))
}

fn is_valid_host(host: &str) -> bool {
    host.len() <= MAX_HOST_BYTES
        && host
            .strip_prefix("*.")
            .unwrap_or(host)
            .split('.')
            .all(is_valid_label)
}

fn is_valid_label(label: &str) -> bool {
    (1..=MAX_LABEL_BYTES).contains(&label.len())
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label
            .bytes()
            .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn network(web_tools: &[&str], allowed: &[&str], additional: &[&str]) -> NetworkConfig {
        let owned = |list: &[&str]| list.iter().map(|item| item.to_string()).collect();
        NetworkConfig {
            web_tools: owned(web_tools),
            allowed_domains: owned(allowed),
            additional_domains: owned(additional),
            ..NetworkConfig::default()
        }
    }

    #[test]
    fn host_grammar_is_exact() {
        let label = "a".repeat(63);
        let longest = format!("{label}.{label}.{label}.{}", "a".repeat(61));
        for host in ["docs.rs", "*.docs.rs", "a-1.b", "localhost", &longest] {
            assert!(is_valid_host(host), "{host}");
        }
        let long_label = "a".repeat(64);
        let too_long = format!("{longest}a");
        for host in [
            "",
            "*",
            "*.",
            "**.rs",
            "a.*.rs",
            "*a.rs",
            "*.*.rs",
            "Docs.rs",
            "docs.rs.",
            ".docs.rs",
            "docs..rs",
            "docs.rs:443",
            "https://docs.rs",
            "docs.rs/x",
            " docs.rs",
            "docs.rs ",
            "-a.rs",
            "a-.rs",
            "a_b.rs",
            "a.rs)",
            &long_label,
            &too_long,
        ] {
            assert!(!is_valid_host(host), "{host:?}");
        }
    }

    #[test]
    fn coverage_follows_the_domain_grant() {
        for (domain, host) in [
            ("docs.rs", "docs.rs"),
            (" Docs.RS ", "docs.rs"),
            ("*", "evil.example"),
            ("*.rs", "docs.rs"),
            ("*.RS", "docs.rs"),
            ("*.rs", "*.docs.rs"),
            ("*.docs.rs", "*.docs.rs"),
        ] {
            assert!(domain_covers(domain.trim(), host), "{domain} covers {host}");
        }
        for (domain, host) in [
            ("docs.rs", "evil.example"),
            ("docs.rs", "*.docs.rs"),
            ("docs.rs", "a.docs.rs"),
            ("*.rs", "rs"),
            ("*.rs", "*.rs.example"),
            ("*.docs.rs", "docs.rs"),
            ("*.docs.rs", "evildocs.rs"),
            ("*.", "docs.rs"),
            ("", "docs.rs"),
        ] {
            assert!(
                !domain_covers(domain, host),
                "{domain} must not cover {host}"
            );
        }
    }

    #[test]
    fn hosts_and_errors_keep_list_order() {
        let net = network(
            &[
                "WebFetch(domain:docs.rs)",
                "WebFetch(domain:evil.example)",
                "websearch",
                "WebFetch(domain:crates.io)",
                "WebFetch(domain:docs.rs)",
            ],
            &["docs.rs"],
            &["crates.io"],
        );
        assert!(!net.web_search_enabled());
        assert_eq!(net.web_fetch_hosts(), ["docs.rs", "crates.io"]);
        let errors = net.web_tool_errors();
        assert_eq!(errors.len(), 2, "{errors:?}");
        assert!(errors[0].contains("evil.example") && errors[0].contains("outside"));
        assert!(errors[1].contains("'websearch' is not valid"));
    }

    #[test]
    fn search_needs_no_domain_grant() {
        let net = network(&["WebSearch"], &[], &[]);
        assert!(net.web_search_enabled());
        assert!(net.web_fetch_hosts().is_empty());
        assert!(net.web_tool_errors().is_empty());
    }
}
