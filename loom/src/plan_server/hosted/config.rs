//! Settings resolved before a hosted planner starts.

use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::str::FromStr;
use std::time::Duration;

use anyhow::{ensure, Context, Result};
use url::Url;

use crate::plan_session::web_fetch::FetchPolicy;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderKind {
    Pomerium,
    EntraAppProxy,
    Authelia,
    TraefikForwardAuth,
    Oauth2Proxy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdentityMode {
    Assertion,
    Headers,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeySource {
    Url(String),
    File(PathBuf),
}

#[derive(Clone, Debug)]
pub struct ProviderConfig {
    pub kind: ProviderKind,
    pub mode: IdentityMode,
    pub assertion_header: String,
    pub key_source: Option<KeySource>,
    pub id_field: String,
    pub name_field: Option<String>,
    pub email_field: Option<String>,
    pub avatar_field: Option<String>,
    pub groups_field: Option<String>,
}

#[derive(Clone, Debug)]
pub struct HostedConfig {
    pub listen: SocketAddr,
    pub port_fixed: bool,
    pub public_url: Option<Url>,
    /// An absent provider enables the open planner.
    pub provider: Option<ProviderConfig>,
    pub trusted_proxies: Vec<IpNet>,
    pub sign_out_url: Option<String>,
    pub repository: PathBuf,
    /// The directory under which Loom creates `plan/<project key>`.
    pub runtime_dir: Option<PathBuf>,
    pub superowners: Vec<String>,
    pub version_pause: Duration,
    pub inbox_read_period: Duration,
    pub claude_turns: u32,
    pub web_fetch: FetchPolicy,
    pub summaries_auto: bool,
}

impl HostedConfig {
    #[cfg(test)]
    pub fn for_tests(repository: PathBuf) -> HostedConfig {
        use std::net::Ipv4Addr;

        HostedConfig {
            listen: SocketAddr::from((Ipv4Addr::LOCALHOST, 0)),
            port_fixed: true,
            public_url: None,
            provider: Some(ProviderConfig {
                kind: ProviderKind::Oauth2Proxy,
                mode: IdentityMode::Headers,
                assertion_header: String::new(),
                key_source: None,
                id_field: "X-Forwarded-User".into(),
                name_field: Some("X-Forwarded-Preferred-Username".into()),
                email_field: Some("X-Forwarded-Email".into()),
                avatar_field: None,
                groups_field: Some("X-Forwarded-Groups".into()),
            }),
            trusted_proxies: vec![IpNet {
                address: IpAddr::V4(Ipv4Addr::LOCALHOST),
                prefix: 32,
            }],
            sign_out_url: None,
            repository,
            runtime_dir: None,
            superowners: Vec::new(),
            version_pause: Duration::from_secs(45),
            inbox_read_period: Duration::from_secs(30 * 24 * 60 * 60),
            claude_turns: 4,
            web_fetch: FetchPolicy::default(),
            summaries_auto: true,
        }
    }

    /// Entra grants and superowner entries match the stable identifier only.
    pub fn email_identifies(&self) -> bool {
        self.provider
            .as_ref()
            .is_none_or(|provider| provider.kind != ProviderKind::EntraAppProxy)
    }
}

/// An IP address and CIDR prefix. A bare address matches a single host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IpNet {
    address: IpAddr,
    prefix: u8,
}

impl FromStr for IpNet {
    type Err = anyhow::Error;

    fn from_str(value: &str) -> Result<Self> {
        let (address, prefix) = match value.split_once('/') {
            Some((address, prefix)) => (address, Some(prefix)),
            None => (value, None),
        };
        let address: IpAddr = address
            .parse()
            .with_context(|| format!("invalid IP address in {value:?}"))?;
        let width = if address.is_ipv4() { 32 } else { 128 };
        let prefix = match prefix {
            Some(prefix) => {
                ensure!(
                    prefix.bytes().all(|byte| byte.is_ascii_digit()),
                    "invalid CIDR prefix in {value:?}"
                );
                prefix
                    .parse::<u8>()
                    .with_context(|| format!("invalid CIDR prefix in {value:?}"))?
            }
            None => width,
        };
        ensure!(prefix <= width, "CIDR prefix exceeds {width} in {value:?}");
        if let IpAddr::V6(v6) = address {
            if let (Some(v4), Some(prefix)) = (v6.to_ipv4_mapped(), prefix.checked_sub(96)) {
                return Ok(Self {
                    address: v4.into(),
                    prefix,
                });
            }
        }
        Ok(Self { address, prefix })
    }
}

impl IpNet {
    /// Tests membership after normalizing an IPv4-mapped peer to IPv4.
    pub fn contains(&self, address: IpAddr) -> bool {
        match (self.address, address.to_canonical()) {
            (IpAddr::V4(network), IpAddr::V4(address)) => {
                let shift = 32 - u32::from(self.prefix);
                network.to_bits().checked_shr(shift) == address.to_bits().checked_shr(shift)
            }
            (IpAddr::V6(network), IpAddr::V6(address)) => {
                let shift = 128 - u32::from(self.prefix);
                network.to_bits().checked_shr(shift) == address.to_bits().checked_shr(shift)
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mapped_proxy_range_matches_native_and_mapped_peers() {
        let range = "::ffff:10.0.0.0/104".parse::<IpNet>().unwrap();
        assert_eq!(range, "10.0.0.0/8".parse().unwrap());
        for peer in ["10.1.2.3", "::ffff:10.1.2.3"] {
            assert!(range.contains(peer.parse().unwrap()));
        }
        assert!(!range.contains("11.0.0.1".parse().unwrap()));
        assert_eq!(
            "::ffff:10.1.2.3".parse::<IpNet>().unwrap(),
            "10.1.2.3/32".parse().unwrap()
        );
    }
}
