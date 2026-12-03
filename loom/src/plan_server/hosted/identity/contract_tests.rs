//! Contracts for `IdentityGate::admit`: `assertion-rejects-foreign-audience`,
//! `assertion-rejects-foreign-issuer`, `assertion-rejects-hmac-algorithm`,
//! `headers-ignored-from-untrusted-peer` and `origin-must-match-public-origin`.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
use serde_json::{json, Value};

use super::{Identified, IdentityDenied, IdentityGate, KeyCache, PersonId};
use crate::plan_server::hosted::config::{
    HostedConfig, IdentityMode, IpNet, KeySource, ProviderConfig, ProviderKind,
};
use crate::web_server::http::RequestHead;

/// A fixed P-256 key pair for these tests only; it signs nothing outside them.
const PRIVATE_PEM: &str = "-----BEGIN PRIVATE KEY-----
MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQgUQLFCPPPRSaj1nTm
hHLHH18jU8TdfY9jUx5L1DvddKKhRANCAATOjtkkuxzX7SbEtZr1flIlWabjw1Ao
Q95QQdsA9IDwe352KljDAcNiXY8RoZbb8vMobKgJFYIJbJUKd0ij01wc
-----END PRIVATE KEY-----
";

const PUBLIC_PEM: &str = "-----BEGIN PUBLIC KEY-----
MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEzo7ZJLsc1+0mxLWa9X5SJVmm48NQ
KEPeUEHbAPSA8Ht+dipYwwHDYl2PEaGW2/LzKGyoCRWCCWyVCndIo9NcHA==
-----END PUBLIC KEY-----
";

const KID: &str = "contract-key";
const PUBLIC_HOST: &str = "planner.example.com";
const ASSERTION_HEADER: &str = "X-Pomerium-Jwt-Assertion";

fn jwks() -> Value {
    json!({ "keys": [{
        "kty": "EC",
        "crv": "P-256",
        "x": "zo7ZJLsc1-0mxLWa9X5SJVmm48NQKEPeUEHbAPSA8Hs",
        "y": "fnYqWMMBw2JdjxGhltvy8yhsqAkVgglslQp3SKPTXBw",
        "kid": KID,
        "alg": "ES256",
        "use": "sig",
    }]})
}

fn peer(ip: IpAddr) -> SocketAddr {
    SocketAddr::new(ip, 40_000)
}

fn loopback() -> SocketAddr {
    peer(IpAddr::V4(Ipv4Addr::LOCALHOST))
}

/// A request head; `extra` names headers the head keeps in `headers` (lowercased).
fn head(host: &str, origin: Option<&str>, websocket: bool, extra: &[(&str, &str)]) -> RequestHead {
    RequestHead {
        method: "GET".into(),
        path: if websocket {
            "/ws".into()
        } else {
            "/api/server".into()
        },
        query: None,
        upgrade_websocket: websocket,
        origin: origin.map(str::to_owned),
        host: Some(host.to_owned()),
        cookie: None,
        content_type: None,
        content_length: None,
        csrf_token: None,
        headers: extra
            .iter()
            .map(|(name, value)| (name.to_ascii_lowercase(), (*value).to_owned()))
            .collect(),
    }
}

fn describe(outcome: &Result<Identified, IdentityDenied>) -> String {
    match outcome {
        Ok(Identified::Person(person)) => format!("Person({})", person.id.0),
        Ok(Identified::OpenVisitor { .. }) => "OpenVisitor".into(),
        Err(IdentityDenied::NotSignedIn { reason }) => format!("NotSignedIn({reason})"),
        Err(IdentityDenied::ForbiddenOrigin) => "ForbiddenOrigin".into(),
        Err(IdentityDenied::ForbiddenHost) => "ForbiddenHost".into(),
    }
}

fn assert_person(outcome: &Result<Identified, IdentityDenied>, id: &str, case: &str) {
    match outcome {
        Ok(Identified::Person(person)) => assert_eq!(person.id, PersonId(id.into()), "{case}"),
        other => panic!("{case}: expected Person({id}), got {}", describe(other)),
    }
}

fn assert_not_signed_in(outcome: &Result<Identified, IdentityDenied>, case: &str) {
    assert!(
        matches!(outcome, Err(IdentityDenied::NotSignedIn { .. })),
        "{case}: expected NotSignedIn, got {}",
        describe(outcome)
    );
}

/// Pomerium in assertion mode with the JWKS in a file and the public URL pinned.
fn pomerium_gate(dir: &Path) -> IdentityGate {
    let path = dir.join("jwks.json");
    std::fs::write(&path, jwks().to_string()).expect("write the JWKS file");
    let source = KeySource::File(path);
    let keys = KeyCache::load(&source).expect("load the JWKS file");
    let mut config = HostedConfig::for_tests(dir.to_path_buf());
    config.public_url = Some(url::Url::parse("https://planner.example.com").unwrap());
    config.provider = Some(ProviderConfig {
        kind: ProviderKind::Pomerium,
        mode: IdentityMode::Assertion,
        assertion_header: ASSERTION_HEADER.into(),
        key_source: Some(source),
        id_field: "sub".into(),
        name_field: Some("name".into()),
        email_field: Some("email".into()),
        avatar_field: Some("picture".into()),
        groups_field: Some("groups".into()),
    });
    IdentityGate::new(&config, Some(keys))
}

fn claims(iss: Option<&str>, aud: &str) -> Value {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let mut claims = json!({ "sub": "ada", "aud": aud, "iat": now, "exp": now + 600 });
    if let Some(iss) = iss {
        claims["iss"] = json!(iss);
    }
    claims
}

fn es256(claims: &Value) -> String {
    let mut header = Header::new(Algorithm::ES256);
    header.kid = Some(KID.into());
    let key = EncodingKey::from_ec_pem(PRIVATE_PEM.as_bytes()).expect("EC signing key");
    encode(&header, claims, &key).expect("sign an ES256 token")
}

fn admit_token(gate: &IdentityGate, token: &str) -> Result<Identified, IdentityDenied> {
    let head = head(PUBLIC_HOST, None, false, &[(ASSERTION_HEADER, token)]);
    gate.admit(&head, loopback(), false)
}

#[test]
fn assertion_rejects_foreign_audience() {
    let dir = tempfile::tempdir().expect("temp dir");
    let gate = pomerium_gate(dir.path());

    let foreign = es256(&claims(Some(PUBLIC_HOST), "other.example.com"));
    assert_not_signed_in(&admit_token(&gate, &foreign), "aud other.example.com");

    let right = es256(&claims(Some(PUBLIC_HOST), PUBLIC_HOST));
    assert_person(
        &admit_token(&gate, &right),
        "ada",
        "aud planner.example.com",
    );
}

#[test]
fn assertion_rejects_foreign_issuer() {
    let dir = tempfile::tempdir().expect("temp dir");
    let gate = pomerium_gate(dir.path());

    for (case, iss) in [
        ("iss other.example.com", Some("other.example.com")),
        ("no iss", None),
    ] {
        let token = es256(&claims(iss, PUBLIC_HOST));
        let outcome = admit_token(&gate, &token);
        assert!(
            matches!(
                outcome,
                Err(IdentityDenied::NotSignedIn {
                    reason: "wrong_issuer"
                })
            ),
            "{case}: expected NotSignedIn(wrong_issuer), got {}",
            describe(&outcome)
        );
    }

    let right = es256(&claims(Some(PUBLIC_HOST), PUBLIC_HOST));
    assert_person(
        &admit_token(&gate, &right),
        "ada",
        "iss planner.example.com",
    );
}

#[test]
fn assertion_rejects_hmac_algorithm() {
    let dir = tempfile::tempdir().expect("temp dir");
    let gate = pomerium_gate(dir.path());
    let body = claims(Some(PUBLIC_HOST), PUBLIC_HOST);
    let jwks_text = jwks().to_string();

    for (case, secret) in [
        ("HS256 keyed with the public key PEM", PUBLIC_PEM.as_bytes()),
        ("HS256 keyed with the JWKS document", jwks_text.as_bytes()),
    ] {
        let mut header = Header::new(Algorithm::HS256);
        header.kid = Some(KID.into());
        let hmac_key = EncodingKey::from_secret(secret).expect("HMAC signing key");
        let token = encode(&header, &body, &hmac_key).expect("sign an HS256 token");
        assert_not_signed_in(&admit_token(&gate, &token), case);
    }

    // The same claims under the real key admit, so the refusals above are the algorithm's.
    assert_person(&admit_token(&gate, &es256(&body)), "ada", "ES256 control");
}

/// Headers mode with oauth2-proxy names and the given trusted proxy list.
fn headers_gate(dir: &Path, trusted: &str) -> IdentityGate {
    let mut config = HostedConfig::for_tests(dir.to_path_buf());
    config.trusted_proxies = vec![trusted.parse::<IpNet>().expect("trusted proxy range")];
    IdentityGate::new(&config, None)
}

#[test]
fn headers_ignored_from_untrusted_peer() {
    let dir = tempfile::tempdir().expect("temp dir");
    let gate = headers_gate(dir.path(), "10.0.0.1/32");
    let request = head(
        "planner.internal",
        None,
        false,
        &[("X-Forwarded-User", "ada")],
    );

    let untrusted = gate.admit(
        &request,
        peer(IpAddr::V4(Ipv4Addr::new(192, 168, 5, 5))),
        false,
    );
    assert_not_signed_in(&untrusted, "peer 192.168.5.5");

    let trusted = gate.admit(
        &request,
        peer(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1))),
        false,
    );
    assert_person(&trusted, "ada", "peer 10.0.0.1");

    let dual_stack: Ipv6Addr = Ipv4Addr::new(10, 0, 0, 1).to_ipv6_mapped();
    let outcome = gate.admit(&request, peer(IpAddr::V6(dual_stack)), false);
    assert_person(&outcome, "ada", "peer ::ffff:10.0.0.1");
}

#[test]
fn origin_must_match_public_origin() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut config = HostedConfig::for_tests(dir.path().to_path_buf());
    config.public_url = Some(url::Url::parse("https://planner.example.com").unwrap());
    let gate = IdentityGate::new(&config, None);
    let identity = [
        ("X-Forwarded-User", "ada"),
        ("X-Forwarded-Email", "ada@example.com"),
    ];

    let evil = head(
        PUBLIC_HOST,
        Some("https://evil.example.com"),
        true,
        &identity,
    );
    let outcome = gate.admit(&evil, loopback(), true);
    assert!(
        matches!(outcome, Err(IdentityDenied::ForbiddenOrigin)),
        "Origin https://evil.example.com: expected ForbiddenOrigin, got {}",
        describe(&outcome)
    );

    let own = head(
        PUBLIC_HOST,
        Some("https://planner.example.com"),
        true,
        &identity,
    );
    assert_person(
        &gate.admit(&own, loopback(), true),
        "ada",
        "matching Origin",
    );
}
