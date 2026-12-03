use std::fs;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use anyhow::{ensure, Context, Result};
use jsonwebtoken::jwk::{
    AlgorithmParameters, EllipticCurve, Jwk, JwkSet, KeyOperations, PublicKeyUse,
};
use jsonwebtoken::{Algorithm, DecodingKey};
use reqwest::blocking::Client;

use crate::plan_server::hosted::config::KeySource;
use crate::plan_server::hosted::oplog::{emit, OpEvent};

const MAX_AGE: Duration = Duration::from_secs(600);
const RETRY_AFTER: Duration = Duration::from_secs(60);

pub(super) struct VerificationKey {
    id: Option<String>,
    pub(super) algorithm: Algorithm,
    pub(super) decoding: DecodingKey,
}

fn verification_key(jwk: Jwk) -> Option<Arc<VerificationKey>> {
    // JWK coordinates are unpadded base64url (43 characters for 32 bytes).
    // The RS256 verifier accepts 2048- through 8192-bit moduli.
    let algorithm = match &jwk.algorithm {
        AlgorithmParameters::EllipticCurve(ec)
            if ec.curve == EllipticCurve::P256 && ec.x.len() == 43 && ec.y.len() == 43 =>
        {
            Algorithm::ES256
        }
        AlgorithmParameters::RSA(rsa)
            if (342..=1366).contains(&rsa.n.len()) && !rsa.e.is_empty() =>
        {
            Algorithm::RS256
        }
        AlgorithmParameters::OctetKeyPair(okp)
            if okp.curve == EllipticCurve::Ed25519 && okp.x.len() == 43 =>
        {
            Algorithm::EdDSA
        }
        _ => return None,
    };
    let common = &jwk.common;
    if common
        .public_key_use
        .as_ref()
        .is_some_and(|u| *u != PublicKeyUse::Signature)
        || common
            .key_operations
            .as_ref()
            .is_some_and(|ops| !ops.contains(&KeyOperations::Verify))
        || common
            .key_algorithm
            .is_some_and(|alg| alg != algorithm.into())
    {
        return None;
    }
    let decoding = DecodingKey::from_jwk(&jwk).ok()?;
    Some(Arc::new(VerificationKey {
        id: jwk.common.key_id,
        algorithm,
        decoding,
    }))
}

fn pem_key(bytes: &[u8]) -> Result<Jwk> {
    let pem = std::str::from_utf8(bytes)?.trim();
    ensure!(
        pem.starts_with("-----BEGIN PUBLIC KEY-----")
            || pem.starts_with("-----BEGIN RSA PUBLIC KEY-----"),
        "expected a public key"
    );
    let key = DecodingKey::from_rsa_pem(bytes)
        .or_else(|_| DecodingKey::from_ec_pem(bytes))
        .or_else(|_| DecodingKey::from_ed_pem(bytes))
        .context("invalid PEM public key")?;
    Jwk::from_decoding_key(&key, None).context("invalid public key material")
}

type Keys = Vec<Arc<VerificationKey>>;

fn read_keys(source: &KeySource) -> Result<Keys> {
    let set: JwkSet = match source {
        KeySource::Url(url) => Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .context("create JWKS client")?
            .get(url)
            .send()
            .context("fetch JWKS")?
            .error_for_status()
            .context("JWKS response")?
            .json()
            .context("parse JWKS")?,
        KeySource::File(path) => {
            let bytes =
                fs::read(path).with_context(|| format!("read keys from {}", path.display()))?;
            match serde_json::from_slice(&bytes) {
                Ok(set) => set,
                Err(_) => JwkSet {
                    keys: vec![pem_key(&bytes)?],
                },
            }
        }
    };
    // A provider can publish an empty JWKS to retire its last signing key.
    let empty_set = set.keys.is_empty();
    let keys: Keys = set.keys.into_iter().filter_map(verification_key).collect();
    ensure!(
        empty_set || !keys.is_empty(),
        "no supported identity verification key"
    );
    for (i, key) in keys.iter().enumerate() {
        ensure!(
            !keys[..i].iter().any(|other| other.id == key.id),
            "ambiguous identity key id"
        );
    }
    Ok(keys)
}

struct State {
    keys: Keys,
    loaded: Instant,
    last_attempt: Option<Instant>,
    refreshing: bool,
}

impl State {
    fn key(&self, id: Option<&str>) -> Option<Arc<VerificationKey>> {
        self.keys.iter().find(|k| k.id.as_deref() == id).cloned()
    }
}

struct Cache {
    source: KeySource,
    state: Mutex<State>,
}

#[derive(Clone)]
pub struct KeyCache(Arc<Cache>);

impl KeyCache {
    pub fn load(source: &KeySource) -> Result<Self> {
        let keys = read_keys(source)?;
        ensure!(
            !keys.is_empty(),
            "identity key source has no usable verification keys"
        );
        let state = State {
            keys,
            loaded: Instant::now(),
            last_attempt: None,
            refreshing: false,
        };
        Ok(Self(Arc::new(Cache {
            source: source.clone(),
            state: Mutex::new(state),
        })))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn lookup(&self, id: Option<&str>, now: Instant) -> Option<Arc<VerificationKey>> {
        let cached = {
            let mut state = self.state();
            let key = state.key(id);
            let fresh = now.saturating_duration_since(state.loaded) <= MAX_AGE;
            let recent = state
                .last_attempt
                .is_some_and(|t| now.saturating_duration_since(t) < RETRY_AFTER);
            if (key.is_some() && fresh) || recent || state.refreshing {
                return key;
            }
            state.refreshing = true;
            state.last_attempt = Some(now);
            key
        };
        if cached.is_some() {
            // A known key can verify the triggering request while its replacement is fetched.
            let cache = self.clone();
            if std::thread::Builder::new()
                .name("identity-key-refresh".into())
                .spawn(move || cache.refresh(now))
                .is_err()
            {
                self.finish_refresh(now, Err(anyhow::anyhow!("could not start refresh thread")));
            }
            cached
        } else {
            self.refresh(now);
            self.state().key(id)
        }
    }

    fn refresh(&self, now: Instant) {
        self.finish_refresh(now, read_keys(&self.0.source));
    }

    fn finish_refresh(&self, now: Instant, result: Result<Keys>) {
        let mut state = self.state();
        state.refreshing = false;
        match result {
            Ok(keys) => {
                state.keys = keys;
                state.loaded = now;
            }
            Err(_) => {
                drop(state);
                // A fetch error may contain a private URL. Keep the event independent of it.
                emit(&OpEvent::Warning {
                    message: "Could not reload identity verification keys".into(),
                });
            }
        }
    }
}
