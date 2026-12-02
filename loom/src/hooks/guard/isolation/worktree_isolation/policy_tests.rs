use serde_json::{json, Value};

use super::policy::{Policy, PolicyError, EMBEDDED};
use super::tests::Fixture;
use super::{containment, git_override, policy_block, traversal, Resolver, Verdict};

#[test]
fn embedded_policy_parses() {
    let policy = Policy::parse(EMBEDDED).unwrap();
    assert!(policy.parent_pair.is_match("../.."));
    assert!(policy.parent_component.is_match("src/../file"));
    assert!(policy.worktree_marker.is_match(".worktrees/stage"));
}

#[test]
fn malformed_policy_is_distinguished_from_an_invalid_regex() {
    let source: Value = serde_json::from_str(EMBEDDED).unwrap();
    for text in ["", "{", "{}"] {
        assert_eq!(Policy::parse(text).err(), Some(PolicyError::Malformed));
    }
    for (pointer, value) in [
        ("/parent_pair", json!("")),
        ("/parent_component", json!("contains\ta tab")),
        ("/git_options", json!([])),
        ("/git_options/0", json!(["-C", "exact", "value"])),
        ("/git_options/0/flag", json!("-C1")),
        ("/git_options/0/token", json!("prefix")),
        ("/git_options/0/fallback", json!("prefix")),
        ("/git_env/0", json!("Git_DIR")),
        ("/opaque_commands/0", json!("sh2")),
        ("/shared_state", json!({"bad/key": {"live_write": "allow"}})),
        ("/shared_state/stages/live_write", json!("skip")),
        ("/defaults/live_write", json!(false)),
    ] {
        let mut policy = source.clone();
        *policy.pointer_mut(pointer).unwrap() = value;
        assert_eq!(
            Policy::parse(&policy.to_string()).err(),
            Some(PolicyError::Malformed),
            "{pointer}"
        );
    }
    for key in [
        "parent_pair",
        "parent_component",
        "worktree_marker",
        "state_marker",
    ] {
        let mut policy = source.clone();
        policy[key] = json!("[");
        assert_eq!(
            Policy::parse(&policy.to_string()).err(),
            Some(PolicyError::InvalidPattern),
            "{key}"
        );
    }
}

#[test]
fn drifted_policy_drives_the_git_and_traversal_checks() {
    let fx = Fixture::new();
    let original = Policy::parse(EMBEDDED).unwrap();
    let mut source: Value = serde_json::from_str(EMBEDDED).unwrap();
    source["git_options"][1]["flag"] = json!("--fixture-root");
    source["parent_pair"] = json!("fixture-parent");
    source["parent_component"] = json!("fixture-component");
    source["shared_state"]["handoffs"]["live_write"] = json!("deny");
    let drifted = Policy::parse(&source.to_string()).unwrap();

    for (cmd, was_blocked) in [
        ("git --fixture-root=/tmp status", false),
        ("git --work-tree=/tmp status", true),
    ] {
        let ctx = fx.context("Bash", &fx.wt, cmd, &[]);
        let parsed = ctx.parse().unwrap();
        let tracked = containment::track(&ctx, parsed);
        let resolver = Resolver::new(&ctx, tracked.scratch_expand);
        assert_eq!(
            git_override::retargets(parsed, &tracked, &resolver, &original),
            was_blocked
        );
        assert_eq!(
            git_override::retargets(parsed, &tracked, &resolver, &drifted),
            !was_blocked
        );
    }

    for cmd in ["cat /x/fixture-parent", "cat /x/fixture-component"] {
        let ctx = fx.context("Bash", &fx.wt, cmd, &[]);
        let parsed = ctx.parse().unwrap();
        let tracked = containment::track(&ctx, parsed);
        let resolver = Resolver::new(&ctx, tracked.scratch_expand);
        assert!(traversal::check(parsed, &tracked, &resolver, &original).is_ok());
        assert!(traversal::check(parsed, &tracked, &resolver, &drifted).is_err());
    }
}

#[test]
fn policy_errors_use_the_shell_messages_and_command_subject() {
    for (error, message) in [
        (PolicyError::Malformed, "is missing or malformed"),
        (PolicyError::InvalidPattern, "contains an invalid pattern"),
    ] {
        let command = "git status";
        let Verdict::Block(block) = policy_block(error, command) else {
            panic!("expected block")
        };
        assert_eq!(block.rule, "policy-load");
        assert_eq!(block.subject.as_deref(), Some(command));
        assert_eq!(block.tool, None);
        assert_eq!(
            block.message,
            format!(" LOOM: BLOCKED - shared worktree policy {message}")
        );
    }
}
