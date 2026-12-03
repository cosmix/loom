mod assertion;
mod forwarded;
mod headers;
mod keys;
pub mod lease;
pub mod open;
pub mod person;

use std::net::SocketAddr;

use super::config::{HostedConfig, IdentityMode, ProviderKind};
use crate::web_server::http::RequestHead;
pub use keys::KeyCache;
pub use lease::IdentityLeases;
pub use person::{Person, PersonId};

#[derive(Debug, PartialEq, Eq)]
pub enum Identified {
    Person(Person),
    OpenVisitor { cookie: Option<String> },
}

#[derive(Debug, PartialEq, Eq)]
pub enum IdentityDenied {
    NotSignedIn { reason: &'static str },
    ForbiddenOrigin,
    ForbiddenHost,
}

#[derive(Clone)]
pub struct IdentityGate {
    config: HostedConfig,
    keys: Option<KeyCache>,
}

impl IdentityGate {
    pub fn new(config: &HostedConfig, keys: Option<KeyCache>) -> Self {
        Self {
            config: config.clone(),
            keys,
        }
    }

    pub fn admit(
        &self,
        head: &RequestHead,
        peer: SocketAddr,
        websocket: bool,
    ) -> Result<Identified, IdentityDenied> {
        let trusted = forwarded::trusted_peer(&self.config.trusted_proxies, peer);
        let pin = self.config.public_url.as_ref();
        if !forwarded::host_allowed(pin, head, trusted) {
            return Err(IdentityDenied::ForbiddenHost);
        }
        let origin = forwarded::public_origin(pin, head, trusted);
        if (head.method == "POST" || websocket || head.upgrade_websocket)
            && (origin.is_none() || origin != head.origin)
        {
            return Err(IdentityDenied::ForbiddenOrigin);
        }
        let Some(provider) = &self.config.provider else {
            let cookie = open::read_cookie(head.cookie.as_deref(), self.config.listen.port());
            return Ok(Identified::OpenVisitor { cookie });
        };
        let person = match provider.mode {
            IdentityMode::Headers => headers::identify(provider, &head.headers, trusted),
            IdentityMode::Assertion if !trusted => Err("untrusted_peer"),
            IdentityMode::Assertion => {
                assertion::identify(provider, head, origin.as_deref(), self.keys.as_ref())
            }
        };
        person
            .map(Identified::Person)
            .map_err(|reason| IdentityDenied::NotSignedIn { reason })
    }

    pub fn public_origin(&self, head: &RequestHead, peer: SocketAddr) -> Option<String> {
        let trusted = forwarded::trusted_peer(&self.config.trusted_proxies, peer);
        forwarded::public_origin(self.config.public_url.as_ref(), head, trusted)
    }

    pub fn sign_out_url(&self, head: &RequestHead, peer: SocketAddr) -> Option<String> {
        let provider = self.config.provider.as_ref()?;
        if let Some(url) = &self.config.sign_out_url {
            return Some(url.clone());
        }
        let path = match provider.kind {
            ProviderKind::EntraAppProxy => {
                return Some("https://login.microsoftonline.com/common/oauth2/v2.0/logout".into());
            }
            ProviderKind::Authelia => return None,
            ProviderKind::Pomerium => "/.pomerium/sign_out",
            ProviderKind::TraefikForwardAuth => "/_oauth/logout",
            ProviderKind::Oauth2Proxy => "/oauth2/sign_out",
        };
        Some(format!("{}{path}", self.public_origin(head, peer)?))
    }
}

#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod tests;
