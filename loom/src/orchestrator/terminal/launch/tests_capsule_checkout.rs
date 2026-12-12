//! Unit tests for `session_settings/contents.rs`: what a capsule carries over
//! from the checkout's own settings.

use std::path::Path;

use super::contents::{capsule_settings, CapsuleInputs};
use super::tests_contents::{build, denies, sandbox, strings, HOOKS_DIR, LOOM_BIN};
use crate::fs::docs_root::DocsRoot;
use crate::models::session::SessionType;
use crate::plan::schema::StageType;
use crate::sandbox::MergedSandboxConfig;
use serde_json::{json, Value};

fn stage_with_checkout(config: &MergedSandboxConfig, checkout: &Value, rooted: bool) -> Value {
    build(SessionType::Stage, config, &[], Some(checkout), rooted)
}

#[test]
fn a_checkout_path_holding_rule_syntax_refuses_the_capsule() {
    let error = capsule_settings(&CapsuleInputs {
        kind: SessionType::Stage,
        sandbox: &sandbox(),
        worktree_rooted: true,
        cwd: Path::new("/repo/.worktrees/s1"),
        state_root: Path::new("/repo/.loom/work"),
        repo_root: Path::new("/repo (copy)"),
        hooks_dir: Path::new(HOOKS_DIR),
        loom_bin: Path::new(LOOM_BIN),
        scratch_dir: Path::new("/scratch/session-1"),
        approved: &[],
        checkout_settings: None,
        denies: &denies(true),
        python3: None,
        python_hooks: &[],
        hidden_sockets: &[],
        workflow_licensed: false,
    })
    .unwrap_err()
    .to_string();
    assert!(error.contains("/repo (copy)"), "{error}");
    assert!(
        error.contains("holds permission-rule syntax characters"),
        "{error}"
    );
}

#[test]
fn checkout_plugin_keys_stay_out_of_the_capsule() {
    let checkout = json!({
        "enabledPlugins": {"codex@openai-codex": true},
        "extraKnownMarketplaces": {"openai-codex": {}}
    });
    for worktree_rooted in [true, false] {
        let settings = stage_with_checkout(&sandbox(), &checkout, worktree_rooted);
        assert!(settings.get("enabledPlugins").is_none());
        assert!(settings.get("extraKnownMarketplaces").is_none());
    }
}

fn denying_other_worktree(mut config: MergedSandboxConfig) -> MergedSandboxConfig {
    let denied = ".worktrees/other/**".to_string();
    config.filesystem.deny_write.push(denied);
    config
}

/// The merged config of a merge resolver on a default `Standard` stage.
fn merge_sandbox() -> MergedSandboxConfig {
    crate::sandbox::merge_config_for(
        &Default::default(),
        &Default::default(),
        StageType::Standard,
        SessionType::Merge,
        &DocsRoot::default(),
    )
}

#[test]
fn the_checkouts_denies_are_carried_and_escape_rules_follow_the_location() {
    let checkout = json!({"permissions": {"deny": [
        "Bash(rm -rf:*)",
        "Read(//secret/**)",
        "Edit(doc/loom/knowledge/**)",
        "Edit(.worktrees/other/**)"
    ]}});
    let config = denying_other_worktree(sandbox());

    // A merge session's own config grants the knowledge directory, so any
    // knowledge deny in its capsule could only come from the checkout.
    let merge_config = denying_other_worktree(merge_sandbox());
    let from_checkout = build(
        SessionType::Merge,
        &merge_config,
        &[],
        Some(&checkout),
        false,
    );
    let deny = strings(&from_checkout, "/permissions/deny");
    assert!(deny.contains(&"Bash(rm -rf:*)".to_string()), "{deny:?}");
    assert!(
        !deny.iter().any(|rule| rule.starts_with("Read(")
            || rule.contains("doc/loom/knowledge")
            || rule == "Edit(.worktrees/other/**)"),
        "{deny:?}"
    );
    let deny_write = strings(&from_checkout, "/sandbox/filesystem/denyWrite");
    assert!(
        !deny_write.contains(&".worktrees/other/**".to_string()),
        "{deny_write:?}"
    );

    let from_worktree = build(SessionType::Stage, &config, &[], Some(&checkout), true);
    let worktree_deny = strings(&from_worktree, "/permissions/deny");
    assert!(worktree_deny.contains(&"Edit(.worktrees/other/**)".to_string()));
    // The checkout's copy is scrubbed; the stage's own config adds it once.
    let knowledge = worktree_deny
        .iter()
        .filter(|rule| rule.contains("doc/loom/knowledge"));
    assert_eq!(knowledge.count(), 1, "{worktree_deny:?}");
    assert!(strings(&from_worktree, "/sandbox/filesystem/denyWrite")
        .contains(&".worktrees/other/**".to_string()));
}
