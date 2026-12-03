use std::path::Path;

use anyhow::{ensure, Context, Result};
use url::Url;

use super::super::config::{IdentityMode, KeySource, ProviderConfig, ProviderKind};
use super::super::identity::KeyCache;
use super::{has_scheme, list, record, Settings};

pub(super) fn provider(
    values: &Settings,
    public_url: Option<&Url>,
    cwd: &Path,
    problems: &mut Vec<String>,
) -> Option<ProviderConfig> {
    let kind = provider_kind(values.text("plan.provider"));
    let mode = match values.text("plan.identity") {
        Some("assertion") => IdentityMode::Assertion,
        None if kind == Some(ProviderKind::Pomerium) => IdentityMode::Assertion,
        _ => IdentityMode::Headers,
    };
    let key_source = key_source(
        values,
        public_url,
        cwd,
        kind.filter(|_| mode == IdentityMode::Assertion),
        problems,
    );
    let kind = kind?;
    let [id, name, email, avatar, groups] = identity_fields(kind);
    let field = |key, default| {
        let text = values.text(key).unwrap_or(default);
        (!text.is_empty()).then(|| text.to_owned())
    };
    let assertion_header = field(
        "plan.assertion_header",
        if kind == ProviderKind::Pomerium {
            "X-Pomerium-Jwt-Assertion"
        } else {
            ""
        },
    )
    .unwrap_or_default();
    let provider = ProviderConfig {
        kind,
        mode,
        key_source,
        assertion_header,
        id_field: values.text("plan.id_field").unwrap_or(id).to_owned(),
        name_field: field("plan.name_field", name),
        email_field: field("plan.email_field", email),
        avatar_field: field("plan.avatar_field", avatar),
        groups_field: field("plan.groups_field", groups),
    };
    check_provider(&provider, values, problems);
    Some(provider)
}

fn provider_kind(name: Option<&str>) -> Option<ProviderKind> {
    use ProviderKind::*;
    match name {
        Some("pomerium") => Some(Pomerium),
        Some("entra-app-proxy") => Some(EntraAppProxy),
        Some("authelia") => Some(Authelia),
        Some("traefik-forward-auth") => Some(TraefikForwardAuth),
        Some("oauth2-proxy") => Some(Oauth2Proxy),
        _ => None,
    }
}

fn key_source(
    values: &Settings,
    public_url: Option<&Url>,
    cwd: &Path,
    assertion: Option<ProviderKind>,
    problems: &mut Vec<String>,
) -> Option<KeySource> {
    let default = public_url
        .filter(|_| assertion == Some(ProviderKind::Pomerium))
        .and_then(|url| url.join("/.well-known/pomerium/jwks.json").ok());
    let source = values
        .text("plan.key_source")
        .or(default.as_ref().map(Url::as_str));
    if source.is_none() && assertion.is_some_and(|kind| kind != ProviderKind::EntraAppProxy) {
        problems.push("plan.key_source: assertion mode needs a key source".into());
    }
    let keys = record(parse_key_source(source?, cwd), "plan.key_source", problems)?;
    record(KeyCache::load(&keys), "plan.key_source", problems);
    Some(keys)
}

fn identity_fields(kind: ProviderKind) -> [&'static str; 5] {
    use ProviderKind::*;
    match kind {
        Pomerium => ["sub", "name", "email", "picture", "groups"],
        EntraAppProxy => [
            "X-Entra-User-Id",
            "X-Entra-User-Name",
            "X-Entra-User-Email",
            "",
            "",
        ],
        Authelia => [
            "Remote-User",
            "Remote-Name",
            "Remote-Email",
            "",
            "Remote-Groups",
        ],
        TraefikForwardAuth => ["X-Forwarded-User", "", "", "", ""],
        Oauth2Proxy => [
            "X-Forwarded-User",
            "X-Forwarded-Preferred-Username",
            "X-Forwarded-Email",
            "",
            "X-Forwarded-Groups",
        ],
    }
}

fn parse_key_source(source: &str, cwd: &Path) -> Result<KeySource> {
    if let Some(path) = source.strip_prefix("file:").filter(|path| !path.is_empty()) {
        return Ok(KeySource::File(cwd.join(path)));
    }
    let url = Url::parse(source).context("expected an https:// URL or file:<path>")?;
    ensure!(
        has_scheme(source, "https") && url.has_host(),
        "expected an https:// URL or file:<path>"
    );
    Ok(KeySource::Url(url.to_string()))
}

fn check_provider(provider: &ProviderConfig, values: &Settings, problems: &mut Vec<String>) {
    if provider.kind == ProviderKind::Authelia && values.text("plan.sign_out_url").is_none() {
        problems.push("plan.sign_out_url: authelia needs a sign-out URL".into());
    }
    if provider.kind == ProviderKind::EntraAppProxy {
        if list(values.text("plan.trusted_proxies")).is_empty() {
            problems.push("plan.trusted_proxies: entra-app-proxy needs --trusted-proxy set to the connector's address".into());
        }
        if provider.mode == IdentityMode::Assertion {
            problems.push(
                "plan.identity: entra-app-proxy sends identity headers, not an assertion".into(),
            );
        }
    } else if provider.mode == IdentityMode::Assertion && provider.assertion_header.is_empty() {
        problems.push("plan.assertion_header: assertion mode needs a header".into());
    }
}
