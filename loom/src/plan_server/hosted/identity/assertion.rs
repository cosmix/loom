use std::time::Instant;

use jsonwebtoken::errors::ErrorKind;
use jsonwebtoken::{decode, decode_header, Algorithm, Validation};
use serde_json::Value;
use url::Url;

use super::{KeyCache, Person};
use crate::plan_server::hosted::config::{ProviderConfig, ProviderKind};
use crate::web_server::http::RequestHead;

pub(super) fn identify(
    provider: &ProviderConfig,
    head: &RequestHead,
    origin: Option<&str>,
    keys: Option<&KeyCache>,
) -> Result<Person, &'static str> {
    let token = head.header(&provider.assertion_header).ok_or("missing")?;
    let header = decode_header(token).map_err(|_| "bad_signature")?;
    if !matches!(
        header.alg,
        Algorithm::ES256 | Algorithm::RS256 | Algorithm::EdDSA
    ) {
        return Err("bad_signature");
    }
    let origin = origin
        .and_then(|s| Url::parse(s).ok())
        .ok_or("wrong_audience")?;
    let host = origin.host_str().ok_or("wrong_audience")?;
    let key = keys
        .ok_or("unknown_key")?
        .lookup(header.kid.as_deref(), Instant::now())
        .ok_or("unknown_key")?;
    if key.algorithm != header.alg {
        return Err("bad_signature");
    }
    let mut validation = Validation::new(key.algorithm);
    validation.set_required_spec_claims(&["aud", "exp"]);
    validation.set_audience(&[host]);
    validation.leeway = 60;
    validation.validate_nbf = true;
    let claims = decode::<Value>(token, &key.decoding, &validation)
        .map_err(|error| refusal(error.kind()))?
        .claims;
    if provider.kind == ProviderKind::Pomerium && claims["iss"].as_str() != Some(host) {
        return Err("wrong_issuer");
    }
    person(provider, &claims)
}

fn refusal(kind: &ErrorKind) -> &'static str {
    match kind {
        ErrorKind::ExpiredSignature | ErrorKind::ImmatureSignature => "expired",
        ErrorKind::InvalidAudience => "wrong_audience",
        ErrorKind::MissingRequiredClaim(field) if field == "aud" => "wrong_audience",
        ErrorKind::MissingRequiredClaim(_) => "missing",
        _ => "bad_signature",
    }
}

fn person(provider: &ProviderConfig, claims: &Value) -> Result<Person, &'static str> {
    let field = |name: &Option<String>| {
        name.as_deref()
            .and_then(|n| claims.get(n))
            .and_then(Value::as_str)
    };
    let groups = match provider.groups_field.as_deref().and_then(|n| claims.get(n)) {
        Some(Value::Array(groups)) => groups.iter().filter_map(Value::as_str).collect::<Vec<_>>(),
        Some(Value::String(groups)) => groups.split(',').collect(),
        _ => Vec::new(),
    };
    Person::from_provider(
        claims
            .get(provider.id_field.as_str())
            .and_then(Value::as_str),
        field(&provider.name_field),
        field(&provider.email_field),
        field(&provider.avatar_field),
        groups,
    )
}
