use std::net::SocketAddr;
use std::path::Path;
use std::time::{Duration, Instant};

use jsonwebtoken::jwk::Jwk;
use jsonwebtoken::{encode, get_current_timestamp, Algorithm, EncodingKey, Header};
use serde_json::{json, Value};

use super::*;
use crate::plan_server::hosted::config::KeySource;
use crate::web_server::http::parse_head;

// PKCS#8 signing keys for the local test issuer.
const EC_PEM: &[u8] = b"-----BEGIN PRIVATE KEY-----
MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQgJxVUsylY37sOzM7O
kXWe0sDRrUBdsNoIlIzBz3Bm6UuhRANCAASsM9SCy6XxuV8UnftWS9qa9CeGpV4Y
ey0oP+7+6j+R5T0+HpRLCtelZ23P+eDADpkz/KIRjCCUUtJzUCqgThYp
-----END PRIVATE KEY-----
";

const RSA_PEM: &[u8] = b"-----BEGIN PRIVATE KEY-----
MIIEvgIBADANBgkqhkiG9w0BAQEFAASCBKgwggSkAgEAAoIBAQDNQzIDp5NbdOnV
CFWMFiC2fKxzW0SKIOkT2sY3fTOKhnrp5fh96zhKi37yucWly9WmrBdmnxLseU6e
1Zz+//M602sU79CYtW7ecdY8aK3PcavKxedAawzC8tcvYr3k7hbjAnIo0OXZanl1
exyN+jj9mCxgH6RkWzin6nweRDoBOfB52FAVwio5596O2e+Z/+jSLmtZyc+qevme
f96gsAy7RmNVL/6Rebh3xQchKvfmHrxqF9IV72aDbykawTK7FHE1mUnWSnfkQVx0
p0ozXaWZJJ0b3Yj92AskVjr3NV1O6rF1+T3a02Z5brh7BYYwNDXPnEbRdJ1nssYp
aFGBtimvAgMBAAECggEAEhrn4clO3CBMh807uSbdLSYuEowYWD6y5bIZuHHuBpKk
wNYsvElFJn4gwnQpv4gNM622RVz+pFEcODJgrgq8KjzVEycGtTw7p+9OlaF+GJrO
1mHtFeeGBqQONaXLWNK6E2f3KIEp5QAumnLeKpUe9cS4aqTKhqJCixJ0buRXDB3R
wWsYyG9ySUl5CsG7CJUEyXDhfxlBoxRYaewizsVp8QQxUbfJn26M/+NJ1MW+L0OA
GJB7OkAVx1vP21UQU84MkQRU5vFteWUuzMCNEPn6BK5eZrRXOmccred5cicwQjeQ
R/QOLc0rWDA4LqAEPWAZg4mD0M26ELMOhy9ttS5zUQKBgQDnXbn5D+RW48WimVXk
x0GAFWv51w0z5qZvqPjQt+AeuCDZvfV/e6CkJvt65HEzOs+i+g7h/2PTHVB3/P2r
E3BCyCBNcu1fyeeVWYZZ3XYIjjZ+Uu4MmQqslbLsWf4r4LPnoHeD6JM9/vbDucfY
uOBhLi+pbuMpGI3gBiJd8g7KRQKBgQDjHfhkn+GpQyGR85ACN80UsUofUU9tQBEV
vfCKKf2hYRXJVhv39d25mW6vsUZJxsesSSBrHEYTYRbnH5zPVFabLN1PnjgkOvH+
SeS378uNKMp/Cy7vcbfyP69K/8vx3OBwZgo1ZCcDITzc3L+LKDBc3naXynt60KT6
O5K7hxW9YwKBgQCvLJOmM5YbA5GbrqUN9p9tLsr1+xEP/s59NF5PCSkzmQ2mTuEV
iLD0GF/HiDb9JsYXC2VBT3BxY3yNnIsjgDA7H/L1MNLw95nTxlimqbq4d5RiyL9b
4nPmf+FcejarWhJciW5z/R+ejPCg+ISLXk7kxWdozYBImUKyH3Ld1mvEUQKBgQCb
yJ3tn4ExEdv/+boI22+vRuBZ1PMPNAfECxHoI19Wh3pjLM5oadwZh7XVi1p0FoY1
lb9H2Q/0EP+dryBnUilJrR9sklFeAJSm4NaimDfd7mHffLNICI+s+aPqZMTmdKP6
VPOhpb3gtrbBpCU6dWme+fUMrxW9q0nOXniKauEtkwKBgCcH9Th1cyRCod5tYGyM
3QLHL8wii8K8YuMDdV7AIc3Sa/dTZNigOYwvzk4AwXPSXos2gEf/B47svWCYnTpE
XWceunbGvHaHghZ1KLXpwvfksctNTuRsPucRoaS6ye6AzBPLL/0vwBOiYPLEecXR
4gMeYLDVoFZqs+Mnr3ZEvpiA
-----END PRIVATE KEY-----
";

const ED_PEM: &[u8] = b"-----BEGIN PRIVATE KEY-----
MC4CAQAwBQYDK2VwBCIEIAgMwWSGGdjW6t/SKNnx95TeopGA9Ji3lJw1ygIbixm7
-----END PRIVATE KEY-----
";

const EC_PUBLIC: &[u8] = b"-----BEGIN PUBLIC KEY-----
MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAErDPUgsul8blfFJ37VkvamvQnhqVe
GHstKD/u/uo/keU9Ph6USwrXpWdtz/ngwA6ZM/yiEYwglFLSc1AqoE4WKQ==
-----END PUBLIC KEY-----
";

fn signing_key(algorithm: Algorithm) -> EncodingKey {
    match algorithm {
        Algorithm::ES256 => EncodingKey::from_ec_pem(EC_PEM),
        Algorithm::RS256 => EncodingKey::from_rsa_pem(RSA_PEM),
        Algorithm::EdDSA => EncodingKey::from_ed_pem(ED_PEM),
        _ => panic!("unsupported test algorithm"),
    }
    .unwrap()
}

fn write_jwks(path: &Path, algorithm: Algorithm, id: &str) {
    let mut jwk = Jwk::from_encoding_key(&signing_key(algorithm), algorithm).unwrap();
    jwk.common.key_id = Some(id.into());
    std::fs::write(path, json!({"keys": [jwk]}).to_string()).unwrap();
}

fn gate(dir: &Path, source: KeySource) -> IdentityGate {
    let mut config = HostedConfig::for_tests(dir.into());
    let provider = config.provider.as_mut().unwrap();
    provider.kind = ProviderKind::Pomerium;
    provider.mode = IdentityMode::Assertion;
    provider.assertion_header = "Assertion".into();
    provider.id_field = "sub".into();
    provider.groups_field = Some("roles".into());
    IdentityGate::new(&config, Some(KeyCache::load(&source).unwrap()))
}

fn claims() -> Value {
    json!({"sub": "ada", "exp": get_current_timestamp() + 600,
           "aud": ["elsewhere", "planner.example"], "iss": "planner.example",
           "roles": ["dev", " ops "]})
}

fn signed(algorithm: Algorithm, kid: Option<&str>, claims: &Value) -> String {
    let mut header = Header::new(algorithm);
    header.kid = kid.map(str::to_owned);
    encode(&header, claims, &signing_key(algorithm)).unwrap()
}

fn head(token: &str) -> RequestHead {
    let request =
        format!("GET / HTTP/1.1\r\nHost: planner.example:8080\r\nAssertion: {token}\r\n\r\n");
    parse_head(request.as_bytes()).unwrap().unwrap()
}

fn peer() -> SocketAddr {
    "127.0.0.1:8000".parse().unwrap()
}

fn admit_token(gate: &IdentityGate, token: &str) -> Result<Person, IdentityDenied> {
    match gate.admit(&head(token), peer(), false)? {
        Identified::Person(person) => Ok(person),
        _ => panic!("expected provider identity"),
    }
}

fn assert_family(algorithm: Algorithm) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("jwks");
    write_jwks(&path, algorithm, "key");
    let gate = gate(dir.path(), KeySource::File(path));
    let token = signed(algorithm, Some("key"), &claims());
    let person = admit_token(&gate, &token).unwrap();
    assert_eq!(person.id.0, "ada");
    assert_eq!(person.groups, ["dev", "ops"]);
}

#[test]
fn test_admit_es256_jwk() {
    assert_family(Algorithm::ES256);
}

#[test]
fn test_admit_rs256_jwk() {
    assert_family(Algorithm::RS256);
}

#[test]
fn test_admit_ed25519_jwk() {
    assert_family(Algorithm::EdDSA);
}

#[test]
fn test_pem_requires_unnamed_key() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("key.pem");
    std::fs::write(&path, EC_PUBLIC).unwrap();
    let gate = gate(dir.path(), KeySource::File(path));
    let mut claims = claims();
    claims["roles"] = json!("dev, ops");
    let person = admit_token(&gate, &signed(Algorithm::ES256, None, &claims)).unwrap();
    assert_eq!(person.groups, ["dev", "ops"]);
    let named = signed(Algorithm::ES256, Some("another"), &claims);
    assert_eq!(
        admit_token(&gate, &named),
        Err(IdentityDenied::NotSignedIn {
            reason: "unknown_key"
        })
    );
}

#[test]
fn test_refuse_invalid_assertion_claims() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("jwks");
    write_jwks(&path, Algorithm::ES256, "key");
    let gate = gate(dir.path(), KeySource::File(path));
    for (field, value, reason) in [
        ("exp", Some(json!(get_current_timestamp() - 120)), "expired"),
        ("nbf", Some(json!(get_current_timestamp() + 120)), "expired"),
        ("exp", None, "missing"),
        ("sub", None, "missing"),
        ("iss", None, "wrong_issuer"),
        ("iss", Some(json!("other")), "wrong_issuer"),
        ("iss", Some(json!(["planner.example"])), "wrong_issuer"),
        ("aud", None, "wrong_audience"),
        ("aud", Some(json!("planner.example:8080")), "wrong_audience"),
    ] {
        let mut claims = claims();
        if let Some(value) = value {
            claims[field] = value;
        } else {
            claims.as_object_mut().unwrap().remove(field);
        }
        let token = signed(Algorithm::ES256, Some("key"), &claims);
        assert_eq!(
            admit_token(&gate, &token),
            Err(IdentityDenied::NotSignedIn { reason }),
            "{field}"
        );
    }
}

#[test]
fn test_refuse_damaged_signature() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("jwks");
    write_jwks(&path, Algorithm::ES256, "key");
    let gate = gate(dir.path(), KeySource::File(path));
    let mut token = signed(Algorithm::ES256, Some("key"), &claims());
    let start = token.rfind('.').unwrap() + 1;
    let replacement = if token.as_bytes()[start] == b'A' {
        "B"
    } else {
        "A"
    };
    token.replace_range(start..start + 1, replacement);
    assert_eq!(
        admit_token(&gate, &token),
        Err(IdentityDenied::NotSignedIn {
            reason: "bad_signature"
        })
    );
}

#[test]
fn test_refresh_unknown_key_once_per_minute() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("jwks");
    write_jwks(&path, Algorithm::ES256, "first");
    let cache = KeyCache::load(&KeySource::File(path.clone())).unwrap();
    let now = Instant::now();
    write_jwks(&path, Algorithm::ES256, "second");
    assert!(cache.lookup(Some("second"), now).is_some());
    write_jwks(&path, Algorithm::ES256, "third");
    assert!(cache
        .lookup(Some("third"), now + Duration::from_secs(59))
        .is_none());
    assert!(cache
        .lookup(Some("third"), now + Duration::from_secs(60))
        .is_some());
}

#[test]
fn test_refresh_retires_known_key_after_ten_minutes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("jwks");
    write_jwks(&path, Algorithm::ES256, "old");
    let cache = KeyCache::load(&KeySource::File(path.clone())).unwrap();
    write_jwks(&path, Algorithm::EdDSA, "new");
    let now = Instant::now() + Duration::from_secs(601);
    assert!(cache.lookup(Some("old"), now).is_some());
    let deadline = Instant::now() + Duration::from_secs(5);
    while cache.lookup(Some("old"), now).is_some() {
        assert!(
            Instant::now() < deadline,
            "background refresh did not retire the old key"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(cache.lookup(Some("new"), now).is_some());
}

#[test]
fn test_failed_refresh_keeps_cached_keys() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("jwks");
    write_jwks(&path, Algorithm::ES256, "old");
    let cache = KeyCache::load(&KeySource::File(path.clone())).unwrap();
    std::fs::remove_file(path).unwrap();
    let now = Instant::now();
    assert!(cache.lookup(Some("missing"), now).is_none());
    assert!(cache.lookup(Some("old"), now).is_some());
}

#[test]
fn test_host_and_origin_checked_before_open_cookie() {
    let dir = tempfile::tempdir().unwrap();
    let mut config = HostedConfig::for_tests(dir.path().into());
    config.public_url = Some("https://planner.example".parse().unwrap());
    config.provider = None;
    let gate = IdentityGate::new(&config, None);
    let mut request = head("ignored");
    request.method = "POST".into();
    assert_eq!(
        gate.admit(&request, peer(), false),
        Err(IdentityDenied::ForbiddenHost)
    );
    request.host = Some("planner.example".into());
    assert_eq!(
        gate.admit(&request, peer(), false),
        Err(IdentityDenied::ForbiddenOrigin)
    );
    request.origin = Some("https://planner.example".into());
    let id = "0123456789abcdef0123456789abcdef";
    request.cookie = Some(format!("loom_plan_visitor_0={id}"));
    assert_eq!(
        gate.admit(&request, peer(), false),
        Ok(Identified::OpenVisitor {
            cookie: Some(id.into())
        })
    );
}

#[test]
fn test_key_load_rejects_unusable_sources() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("jwks");
    let source = KeySource::File(path.clone());
    assert!(KeyCache::load(&source).is_err());
    let ec = Jwk::from_encoding_key(&signing_key(Algorithm::ES256), Algorithm::ES256).unwrap();
    for change in [
        json!({"use": "enc"}),
        json!({"key_ops": ["encrypt"]}),
        json!({"alg": "HS256"}),
        json!({"crv": "P-384"}),
    ] {
        let mut jwk = serde_json::to_value(&ec).unwrap();
        jwk.as_object_mut()
            .unwrap()
            .extend(change.as_object().unwrap().clone());
        std::fs::write(&path, json!({"keys": [jwk]}).to_string()).unwrap();
        assert!(KeyCache::load(&source).is_err(), "{change}");
    }
    for bytes in [br#"{"keys":[]}"#.as_slice(), b"broken PEM", EC_PEM] {
        std::fs::write(&path, bytes).unwrap();
        assert!(KeyCache::load(&source).is_err());
    }
}

#[test]
fn test_untrusted_peer_cannot_choose_assertion_audience() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("jwks");
    write_jwks(&path, Algorithm::EdDSA, "key");
    let mut gate = gate(dir.path(), KeySource::File(path));
    let mut claims = claims();
    claims["aud"] = json!("elsewhere.example");
    claims["iss"] = json!("elsewhere.example");
    let token = signed(Algorithm::EdDSA, Some("key"), &claims);
    let outside = "192.0.2.1:8000".parse().unwrap();
    let mut request = head(&token);
    request.host = Some("elsewhere.example".into());
    request.headers.extend([
        ("x-forwarded-host".into(), "elsewhere.example".into()),
        ("x-forwarded-proto".into(), "https".into()),
    ]);
    assert_eq!(
        gate.admit(&request, outside, false),
        Err(IdentityDenied::NotSignedIn {
            reason: "untrusted_peer"
        })
    );
    assert!(gate.admit(&request, peer(), false).is_ok());
    gate.config.trusted_proxies.clear();
    assert!(gate.admit(&request, outside, false).is_ok());
}

#[test]
fn test_sign_out_uses_provider_and_public_origin() {
    let dir = tempfile::tempdir().unwrap();
    let mut config = HostedConfig::for_tests(dir.path().into());
    let request = head("unused");
    for (kind, expected) in [
        (
            ProviderKind::Pomerium,
            Some("http://planner.example:8080/.pomerium/sign_out"),
        ),
        (
            ProviderKind::TraefikForwardAuth,
            Some("http://planner.example:8080/_oauth/logout"),
        ),
        (
            ProviderKind::Oauth2Proxy,
            Some("http://planner.example:8080/oauth2/sign_out"),
        ),
        (
            ProviderKind::EntraAppProxy,
            Some("https://login.microsoftonline.com/common/oauth2/v2.0/logout"),
        ),
        (ProviderKind::Authelia, None),
    ] {
        config.provider.as_mut().unwrap().kind = kind;
        let gate = IdentityGate::new(&config, None);
        assert_eq!(gate.sign_out_url(&request, peer()).as_deref(), expected);
    }
    config.sign_out_url = Some("https://login.example/logout".into());
    assert_eq!(
        IdentityGate::new(&config, None).sign_out_url(&request, peer()),
        config.sign_out_url
    );
    config.provider = None;
    assert_eq!(
        IdentityGate::new(&config, None).sign_out_url(&request, peer()),
        None
    );
}
