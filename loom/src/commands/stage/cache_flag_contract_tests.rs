//! Contract: `--no-cache` is a `Refresh` value passed down, never a process
//! environment write, and the environment's bypass crosses the relay as
//! `Bypass`.

use super::acceptance_runner::{cache_policy_for, requested_policy};
use crate::relay::HostJobRequest;
use crate::verify::criteria::CachePolicy;
use serial_test::serial;

const CACHE_VAR: &str = "LOOM_ACCEPTANCE_CACHE";

#[test]
#[serial]
fn no_cache_leaves_the_environment_alone() {
    let saved = std::env::var(CACHE_VAR).ok();
    std::env::remove_var(CACHE_VAR);

    let refresh = cache_policy_for(true);
    let plain = cache_policy_for(false);
    let after = std::env::var(CACHE_VAR).ok();

    match saved {
        Some(value) => std::env::set_var(CACHE_VAR, value),
        None => std::env::remove_var(CACHE_VAR),
    }
    assert_eq!(refresh, Some(CachePolicy::Refresh));
    assert_eq!(plain, None);
    assert_eq!(after, None, "the flag must not write {CACHE_VAR}");
}

#[test]
fn env_bypass_crosses_the_relay_as_bypass() {
    use CachePolicy::{Bypass, Refresh, Use};
    assert_eq!(requested_policy(false, Use), Use);
    assert_eq!(requested_policy(false, Bypass), Bypass);
    assert_eq!(requested_policy(true, Use), Refresh);
    assert_eq!(requested_policy(true, Bypass), Refresh);

    let request = HostJobRequest {
        head: "abc123".to_string(),
        tree_digest: "digest".to_string(),
        cache: Bypass,
        criteria: None,
        contracts: false,
        replacements: Vec::new(),
        at_base: false,
    };
    let json = serde_json::to_string(&request).unwrap();
    assert!(json.contains(r#""cache":"bypass""#), "{json}");
    let back: HostJobRequest = serde_json::from_str(&json).unwrap();
    assert_eq!(back, request);
    assert_eq!(back.cache, Bypass);

    let legacy = r#"{"head":"abc123","tree_digest":"digest","cache":"use","no_cache":true}"#;
    assert!(
        serde_json::from_str::<HostJobRequest>(legacy).is_err(),
        "a request naming no_cache must be refused"
    );
}
