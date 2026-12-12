//! Contract: a `web_tools` opt-in must be well formed and covered by the same
//! network section's domain grant, at plan level and at stage level, because
//! Claude Code adds a `WebFetch` domain rule's host to the sandbox's allowed
//! hosts.

use super::{validate_sandbox_config, validate_stage_sandbox_config};
use crate::plan::schema::types::{
    NetworkConfig, SandboxConfig, StageSandboxConfig, ValidationError,
};

const STAGE: &str = "s1";

fn owned(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn network(web_tools: &[&str], allowed: &[&str], additional: &[&str]) -> NetworkConfig {
    NetworkConfig {
        allowed_domains: owned(allowed),
        additional_domains: owned(additional),
        web_tools: owned(web_tools),
        ..NetworkConfig::default()
    }
}

/// The `web_tools` errors of `net` validated as a plan's network section and
/// as a stage's, each list holding the errors that name `entry` or `web_tools`.
fn web_errors(net: &NetworkConfig, entry: &str) -> [Vec<ValidationError>; 2] {
    let mut plan_errors = Vec::new();
    let plan = SandboxConfig {
        network: net.clone(),
        ..SandboxConfig::default()
    };
    validate_sandbox_config(&plan, &mut plan_errors);
    let mut stage_errors = Vec::new();
    let stage = StageSandboxConfig {
        network: Some(net.clone()),
        ..StageSandboxConfig::default()
    };
    validate_stage_sandbox_config(&stage, &mut stage_errors, STAGE);
    let relevant = |errors: Vec<ValidationError>| -> Vec<ValidationError> {
        let names =
            |e: &ValidationError| e.message.contains(entry) || e.message.contains("web_tools");
        errors.into_iter().filter(names).collect()
    };
    [relevant(plan_errors), relevant(stage_errors)]
}

fn assert_passes(entry: &str, allowed: &[&str], additional: &[&str]) {
    let [plan, stage] = web_errors(&network(&[entry], allowed, additional), entry);
    assert!(
        plan.is_empty(),
        "plan: {entry} with {allowed:?}/{additional:?}: {plan:?}"
    );
    assert!(
        stage.is_empty(),
        "stage: {entry} with {allowed:?}/{additional:?}: {stage:?}"
    );
}

fn assert_refused(entry: &str, allowed: &[&str]) {
    let [plan, stage] = web_errors(&network(&[entry], allowed, &[]), entry);
    let named = |errors: &[ValidationError]| errors.iter().any(|e| e.message.contains(entry));
    assert!(
        named(&plan),
        "plan: {entry} with {allowed:?} must be refused: {plan:?}"
    );
    assert!(
        named(&stage),
        "stage: {entry} with {allowed:?} must be refused: {stage:?}"
    );
    assert!(plan.iter().all(|e| e.stage_id.is_none()), "{plan:?}");
    let in_stage = |e: &ValidationError| e.stage_id.as_deref() == Some(STAGE);
    assert!(stage.iter().any(in_stage), "{stage:?}");
}

#[test]
fn a_web_opt_in_must_be_covered_by_the_network_grant() {
    let fetch = "WebFetch(domain:docs.rs)";
    assert_passes(fetch, &["docs.rs"], &[]);
    assert_passes(fetch, &["*.rs"], &[]);
    assert_passes(fetch, &[], &["docs.rs"]);
    assert_passes("WebSearch", &[], &[]);

    assert_refused(fetch, &["crates.io"]);
    // Malformed entries are refused even under a grant that would cover any host.
    let grant_everything = ["*", "docs.rs", "*.rs"];
    for malformed in [
        "WebFetch(domain:*)",
        "WebFetch",
        "WebFetch(docs.rs)",
        "webfetch(domain:docs.rs)",
        "WebFetch(domain:Docs.rs)",
    ] {
        assert_refused(malformed, &grant_everything);
    }
    // An apex is not under its own wildcard; a wildcard host is not under a literal grant.
    assert_refused("WebFetch(domain:rs)", &["*.rs"]);
    assert_refused("WebFetch(domain:*.docs.rs)", &["docs.rs"]);
}
