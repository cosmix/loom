//! Contracts of the capsule's outer walls: every launched session kind refuses
//! bypass-permissions mode, and the web tools stay denied unless the stage's
//! network section opts a host in that its own domain grant covers.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;

use super::tests_session_settings::{
    checkout, default_sandbox, read_capsule, strings, write_capsule, Checkout, ALL_KINDS,
};
use crate::models::session::SessionType;
use crate::orchestrator::terminal::launch::session_settings::contents::SESSION_TOOL_DENIES;
use crate::sandbox::MergedSandboxConfig;

const SESSION: &str = "session-ow1";

/// The capsule `kind` gets for a session running in `cwd`.
fn capsule(
    checkout: &Checkout,
    kind: SessionType,
    cwd: &Path,
    sandbox: &MergedSandboxConfig,
) -> Value {
    let hooks = Some(checkout.hooks_dir.as_path());
    let path = write_capsule(checkout, SESSION, kind, cwd, sandbox, hooks)
        .unwrap_or_else(|error| panic!("{kind}: the capsule must be written: {error:#}"));
    read_capsule(&path)
}

/// The default sandbox with `allowed` as its domain grant and `web_tools` as
/// its web opt-ins.
fn with_network(allowed: &[&str], web_tools: &[&str]) -> MergedSandboxConfig {
    let mut sandbox = default_sandbox();
    sandbox.network.allowed_domains = allowed.iter().map(|d| (*d).to_owned()).collect();
    sandbox.network.web_tools = web_tools.iter().map(|t| (*t).to_owned()).collect();
    sandbox
}

/// `/permissions/allow` and `/permissions/deny` of a capsule.
struct Rules {
    allow: BTreeSet<String>,
    deny: BTreeSet<String>,
}

impl Rules {
    fn of(capsule: &Value) -> Self {
        Self {
            allow: strings(capsule, "/permissions/allow"),
            deny: strings(capsule, "/permissions/deny"),
        }
    }

    fn fetch_allows(&self) -> Vec<&String> {
        let fetch = |rule: &&String| rule.starts_with("WebFetch");
        self.allow.iter().filter(fetch).collect()
    }

    fn assert_both_denied(&self, case: &str) {
        for tool in ["WebFetch", "WebSearch"] {
            assert!(
                self.deny.contains(tool),
                "{case}: {tool} not denied in {:?}",
                self.deny
            );
        }
        let fetch = self.fetch_allows();
        assert!(fetch.is_empty(), "{case}: WebFetch allowed by {fetch:?}");
    }
}

#[test]
fn every_capsule_kind_disables_bypass_permissions_mode() {
    let checkout = checkout();
    let sandbox = default_sandbox();
    for kind in ALL_KINDS.into_iter().chain([SessionType::Contract]) {
        for cwd in [&checkout.worktree, &checkout.repo] {
            let capsule = capsule(&checkout, kind, cwd, &sandbox);
            let mode = capsule.pointer("/permissions/disableBypassPermissionsMode");
            assert_eq!(
                mode.and_then(Value::as_str),
                Some("disable"),
                "{kind} in {}: {capsule}",
                cwd.display()
            );
        }
    }
}

/// A `WebFetch` opt-in for a covered host is allowed, not shadowed by the bare
/// deny, and leaves `WebSearch` denied.
fn assert_fetch_opted_in(opted: &Rules) {
    let rule = "WebFetch(domain:docs.rs)";
    assert!(
        opted.allow.contains(rule),
        "{rule} missing: {:?}",
        opted.allow
    );
    let deny = &opted.deny;
    assert!(
        !deny.contains("WebFetch"),
        "bare deny shadows the opt-in: {deny:?}"
    );
    assert!(deny.contains("WebSearch"), "{deny:?}");
}

/// A `WebSearch` opt-in alone allows search and keeps `WebFetch` denied.
fn assert_search_opted_in(search: &Rules) {
    assert!(search.deny.contains("WebFetch"), "{:?}", search.deny);
    assert!(!search.deny.contains("WebSearch"), "{:?}", search.deny);
    assert!(search.allow.contains("WebSearch"), "{:?}", search.allow);
}

/// No capsule denies the agent-team tools, and the planner-shared tool denies
/// hold neither web tool.
fn assert_peer_tools_allowed(capsules: &[&Rules]) {
    for rules in capsules {
        for peer in ["SendMessage", "ListAgents"] {
            assert!(
                !rules.deny.contains(peer),
                "{peer} denied: {:?}",
                rules.deny
            );
        }
    }
    for tool in ["WebFetch", "WebSearch"] {
        let shared = SESSION_TOOL_DENIES.contains(&tool);
        assert!(!shared, "{tool} in SESSION_TOOL_DENIES");
    }
}

#[test]
fn web_tools_are_denied_unless_a_covered_host_is_opted_in() {
    let checkout = checkout();
    let stage = |sandbox: &MergedSandboxConfig| {
        let worktree = &checkout.worktree;
        Rules::of(&capsule(&checkout, SessionType::Stage, worktree, sandbox))
    };
    let plain_stage = stage(&default_sandbox());
    plain_stage.assert_both_denied("stage, default sandbox");
    let repo = &checkout.repo;
    let plain_merge = Rules::of(&capsule(
        &checkout,
        SessionType::Merge,
        repo,
        &default_sandbox(),
    ));
    plain_merge.assert_both_denied("merge, default sandbox");

    let granted_only = stage(&with_network(&["docs.rs"], &[]));
    granted_only.assert_both_denied("a domain grant without web_tools");

    let opted = stage(&with_network(&["docs.rs"], &["WebFetch(domain:docs.rs)"]));
    assert_fetch_opted_in(&opted);

    let evil = ["WebFetch(domain:evil.example)"];
    let uncovered = stage(&with_network(&["docs.rs"], &evil));
    uncovered.assert_both_denied("an uncovered host");
    let added = &uncovered.allow ^ &granted_only.allow;
    assert!(
        added.is_empty(),
        "an uncovered opt-in changed allow: {added:?}"
    );

    let search = stage(&with_network(&[], &["WebSearch"]));
    assert_search_opted_in(&search);

    let all = [
        &plain_stage,
        &plain_merge,
        &granted_only,
        &opted,
        &uncovered,
        &search,
    ];
    assert_peer_tools_allowed(&all);
}
