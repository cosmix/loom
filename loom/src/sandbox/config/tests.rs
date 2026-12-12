//! Tests for sandbox configuration and path validation.

use super::*;
use crate::models::session::SessionType;

#[test]
fn test_expand_tilde() {
    let home = env::var("HOME").unwrap();
    assert_eq!(expand_tilde("~/test"), format!("{}/test", home));
    assert_eq!(expand_tilde("/absolute/path"), "/absolute/path");
    assert_eq!(expand_tilde("relative/path"), "relative/path");
}

#[test]
fn test_expand_env_vars() {
    env::set_var("TEST_VAR", "test_value");
    assert_eq!(expand_env_vars("${TEST_VAR}/path"), "test_value/path");
    assert_eq!(expand_env_vars("$TEST_VAR/path"), "test_value/path");
    assert_eq!(
        expand_env_vars("prefix/${TEST_VAR}/suffix"),
        "prefix/test_value/suffix"
    );
    assert_eq!(expand_env_vars("no_vars_here"), "no_vars_here");
    env::remove_var("TEST_VAR");
}

#[test]
fn test_expand_env_vars_overlapping_names() {
    env::set_var("TEST_HOME", "/home");
    env::set_var("TEST_HOME_DIR", "/home/user/dir");

    // The longer variable name should NOT have its prefix replaced
    let result = expand_env_vars("$TEST_HOME_DIR/foo");
    assert_eq!(result, "/home/user/dir/foo");

    // Both should work independently
    let result = expand_env_vars("$TEST_HOME and $TEST_HOME_DIR");
    assert_eq!(result, "/home and /home/user/dir");

    // Test with ${} form as well
    let result = expand_env_vars("${TEST_HOME_DIR}/foo");
    assert_eq!(result, "/home/user/dir/foo");

    let result = expand_env_vars("${TEST_HOME} and ${TEST_HOME_DIR}");
    assert_eq!(result, "/home and /home/user/dir");

    // Clean up
    env::remove_var("TEST_HOME");
    env::remove_var("TEST_HOME_DIR");
}

#[test]
fn test_expand_env_vars_undefined() {
    // Make sure these variables are not defined
    env::remove_var("UNDEFINED_VAR_TEST");
    env::remove_var("ALSO_UNDEFINED");

    // Undefined variables should be preserved as-is
    let result = expand_env_vars("$UNDEFINED_VAR_TEST/path");
    assert_eq!(result, "$UNDEFINED_VAR_TEST/path");

    let result = expand_env_vars("${UNDEFINED_VAR_TEST}/path");
    assert_eq!(result, "${UNDEFINED_VAR_TEST}/path");

    // Mix of defined and undefined
    env::set_var("DEFINED_VAR", "value");
    let result = expand_env_vars("$DEFINED_VAR/$ALSO_UNDEFINED");
    assert_eq!(result, "value/$ALSO_UNDEFINED");

    env::remove_var("DEFINED_VAR");
}

#[test]
fn test_merge_config_stage_overrides() {
    let plan = SandboxConfig {
        enabled: true,
        auto_allow: true,
        allow_unsandboxed_escape: false,
        excluded_commands: vec!["loom".to_string()],
        filesystem: FilesystemConfig::default(),
        network: NetworkConfig::default(),
        linux: LinuxConfig::default(),
        permission_mode: None,
        command_confinement: CommandConfinement::default(),
    };

    let stage = StageSandboxConfig {
        enabled: Some(false),
        auto_allow: None,
        allow_unsandboxed_escape: Some(true),
        excluded_commands: vec!["git".to_string()],
        filesystem: None,
        network: None,
        linux: None,
        permission_mode: None,
        command_confinement: None,
    };

    let merged = merge_config(&plan, &stage, StageType::Standard, &DocsRoot::default());

    assert!(!merged.enabled); // Overridden
    assert!(merged.auto_allow); // From plan
    assert!(merged.allow_unsandboxed_escape); // Overridden
    assert_eq!(merged.excluded_commands, vec!["loom", "git"]); // Merged
}

#[test]
fn test_merge_config_knowledge_stage() {
    let plan = SandboxConfig {
        enabled: true,
        auto_allow: true,
        allow_unsandboxed_escape: false,
        excluded_commands: vec!["loom".to_string()],
        filesystem: FilesystemConfig {
            deny_read: vec![],
            deny_write: vec!["doc/loom/knowledge/**".to_string()],
            allow_write: vec![],
        },
        network: NetworkConfig::default(),
        linux: LinuxConfig::default(),
        permission_mode: Some(PermissionMode::Auto),
        command_confinement: CommandConfinement::default(),
    };

    let stage = StageSandboxConfig::default();

    let merged = merge_config(&plan, &stage, StageType::Knowledge, &DocsRoot::default());

    // A knowledge stage must have doc/loom/knowledge/** granted in
    // allow_write, and the plan's own (stale) deny_write entry for it
    // must be stripped: `loom knowledge update` is a Bash subprocess that
    // runs INSIDE this sandbox, so it needs the same OS-enforced write
    // grant a plan's allow_write gets, and a leftover deny would win over
    // any allow and block the CLI outright.
    assert!(merged
        .filesystem
        .allow_write
        .contains(&"doc/loom/knowledge/**".to_string()));
    assert!(!merged
        .filesystem
        .deny_write
        .iter()
        .any(|p| p.starts_with("doc/loom/knowledge")));
}

#[test]
fn test_merge_config_grants_the_knowledge_dir_of_a_docs_root() {
    let mut plan = SandboxConfig::default();
    plan.filesystem.deny_write = vec!["docs/loom/knowledge/**".to_string()];
    let root = DocsRoot::parse("docs").unwrap();

    let merged = merge_config(
        &plan,
        &StageSandboxConfig::default(),
        StageType::Knowledge,
        &root,
    );

    assert!(merged
        .filesystem
        .allow_write
        .contains(&"docs/loom/knowledge/**".to_string()));
    assert!(!merged
        .filesystem
        .allow_write
        .contains(&"doc/loom/knowledge/**".to_string()));
    assert!(!merged
        .filesystem
        .deny_write
        .iter()
        .any(|path| path.starts_with("docs/loom/knowledge")));
}

#[test]
fn test_merge_config_integration_verify_stage() {
    let plan = SandboxConfig {
        enabled: true,
        auto_allow: true,
        allow_unsandboxed_escape: false,
        excluded_commands: vec!["loom".to_string()],
        filesystem: FilesystemConfig::default(),
        network: NetworkConfig::default(),
        linux: LinuxConfig::default(),
        permission_mode: Some(PermissionMode::Auto),
        command_confinement: CommandConfinement::default(),
    };

    let stage = StageSandboxConfig::default();

    let merged = merge_config(
        &plan,
        &stage,
        StageType::IntegrationVerify,
        &DocsRoot::default(),
    );

    // An IntegrationVerify session only records memories: no grant, and the
    // directory itself is denied.
    assert!(!merged
        .filesystem
        .allow_write
        .contains(&"doc/loom/knowledge/**".to_string()));
    assert_eq!(knowledge_denies(&merged), ["doc/loom/knowledge"]);
}

/// The `deny_write` entries naming a knowledge directory.
fn knowledge_denies(merged: &MergedSandboxConfig) -> Vec<&str> {
    merged
        .filesystem
        .deny_write
        .iter()
        .map(String::as_str)
        .filter(|path| path.contains("loom/knowledge"))
        .collect()
}

#[test]
fn a_merge_session_of_a_standard_stage_holds_the_knowledge_grant() {
    let merged = merge_config_for(
        &SandboxConfig::default(),
        &StageSandboxConfig::default(),
        StageType::Standard,
        SessionType::Merge,
        &DocsRoot::default(),
    );

    assert!(merged
        .filesystem
        .allow_write
        .contains(&"doc/loom/knowledge/**".to_string()));
    assert!(knowledge_denies(&merged).is_empty());
}

#[test]
fn a_standard_stage_denies_the_knowledge_dir_of_a_docs_root() {
    let merged = merge_config(
        &SandboxConfig::default(),
        &StageSandboxConfig::default(),
        StageType::Standard,
        &DocsRoot::parse("docs").unwrap(),
    );

    assert_eq!(knowledge_denies(&merged), ["docs/loom/knowledge"]);
}

/// The merged `deny_write` of a `Standard` stage under a plan denying `entry`.
fn deny_write_with_authored(entry: &str) -> Vec<String> {
    let mut plan = SandboxConfig::default();
    plan.filesystem.deny_write = vec![entry.to_string()];
    let stage = StageSandboxConfig::default();
    merge_config(&plan, &stage, StageType::Standard, &DocsRoot::default())
        .filesystem
        .deny_write
}

#[test]
fn only_a_literal_ancestor_deny_replaces_the_knowledge_directory_deny() {
    // A deny beneath an emitted directory deny aborts bubblewrap.
    assert_eq!(deny_write_with_authored("doc"), ["doc"]);
    // Bubblewrap skips a glob, so it covers nothing.
    assert_eq!(
        deny_write_with_authored("doc/**"),
        ["doc/**", "doc/loom/knowledge"]
    );
    // Ancestors are compared by path component, however they are spelled.
    for spelled in ["doc//loom", "doc/./loom", "./doc/loom/"] {
        assert_eq!(deny_write_with_authored(spelled), [spelled]);
    }
}

// =========================================================================
// Permission Mode resolution tests
// =========================================================================

#[test]
fn test_default_mode_for_stage_type() {
    assert_eq!(default_mode_for(StageType::Standard), PermissionMode::Auto);
    assert_eq!(
        default_mode_for(StageType::IntegrationVerify),
        PermissionMode::Auto
    );
    assert_eq!(default_mode_for(StageType::Knowledge), PermissionMode::Auto);
    assert_eq!(
        default_mode_for(StageType::KnowledgeDistill),
        PermissionMode::Auto
    );
}

#[test]
fn test_merge_config_permission_mode_precedence() {
    let plan = SandboxConfig {
        permission_mode: Some(PermissionMode::Plan),
        ..SandboxConfig::default()
    };

    // Stage override beats plan override
    let stage_override = StageSandboxConfig {
        permission_mode: Some(PermissionMode::AcceptEdits),
        ..StageSandboxConfig::default()
    };
    let merged = merge_config(
        &plan,
        &stage_override,
        StageType::Standard,
        &DocsRoot::default(),
    );
    assert_eq!(merged.permission_mode, PermissionMode::AcceptEdits);

    // No stage override: plan wins over default
    let merged = merge_config(
        &plan,
        &StageSandboxConfig::default(),
        StageType::Standard,
        &DocsRoot::default(),
    );
    assert_eq!(merged.permission_mode, PermissionMode::Plan);

    // No plan / no stage override: stage type default
    let plan_default = SandboxConfig::default();
    let merged = merge_config(
        &plan_default,
        &StageSandboxConfig::default(),
        StageType::Standard,
        &DocsRoot::default(),
    );
    assert_eq!(merged.permission_mode, PermissionMode::Auto);

    let merged = merge_config(
        &plan_default,
        &StageSandboxConfig::default(),
        StageType::Knowledge,
        &DocsRoot::default(),
    );
    assert_eq!(merged.permission_mode, PermissionMode::Auto);
}

#[test]
fn standard_stage_defaults_to_auto() {
    assert_eq!(
        default_mode_for(StageType::Standard),
        PermissionMode::Auto,
        "Standard stages should default to Auto"
    );
    assert_eq!(
        default_mode_for(StageType::IntegrationVerify),
        PermissionMode::Auto,
        "IntegrationVerify stages should default to Auto"
    );
}

/// The merged config of a default plan and a default Standard stage.
fn default_merged() -> MergedSandboxConfig {
    merge_config(
        &SandboxConfig::default(),
        &StageSandboxConfig::default(),
        StageType::Standard,
        &DocsRoot::default(),
    )
}

#[test]
fn validate_config_refuses_bypass_a_disabled_sandbox_and_an_unsandboxed_escape() {
    let safe = default_merged();
    for mode in [
        PermissionMode::Default,
        PermissionMode::AcceptEdits,
        PermissionMode::Auto,
        PermissionMode::Plan,
    ] {
        let mut config = safe.clone();
        config.permission_mode = mode;
        assert!(
            validate_config(&config).is_ok(),
            "{mode:?} must be accepted"
        );
    }

    let mut bypass = safe.clone();
    bypass.permission_mode = PermissionMode::BypassPermissions;
    let mut disabled = safe.clone();
    disabled.enabled = false;
    let mut escape = safe;
    escape.allow_unsandboxed_escape = true;
    for (config, setting) in [
        (bypass, "bypass-permissions"),
        (disabled, "sandbox.enabled=false"),
        (escape, "allow_unsandboxed_escape=true"),
    ] {
        let err = validate_config(&config).unwrap_err();
        let text = err.to_string();
        assert!(
            text.contains(setting) && text.contains("not permitted"),
            "{text}"
        );
        assert!(err.is::<preflight::SandboxPreflightRefusal>(), "{text}");
    }
}

// =========================================================================
// Sandbox Hardening Tests
// =========================================================================

#[test]
fn test_default_deny_read_contains_worktree_escape_patterns() {
    let config = FilesystemConfig::default();

    // Session settings drop every `../` entry, so a default holding one would
    // deny nothing: none may be listed.
    assert!(
        !config.deny_read.contains(&"../../**".to_string()),
        "deny_read must not list the dead ../../** entry"
    );
    assert!(
        !config.deny_read.contains(&"../.worktrees/**".to_string()),
        "deny_read must not list the dead ../.worktrees/** entry"
    );
    assert!(
        !config.deny_read.iter().any(|path| path.contains("../")),
        "{:?}",
        config.deny_read
    );

    // Verify credential directories are still there
    assert!(config.deny_read.contains(&"~/.ssh/**".to_string()));
    assert!(config.deny_read.contains(&"~/.aws/**".to_string()));
}

#[test]
fn default_deny_read_carves_out_daemon_secrets() {
    let config = FilesystemConfig::default();
    for name in crate::fs::permissions::state_root::STATE_ROOT_SECRET_FILES {
        let path = format!(".loom/work/{name}");
        assert!(config.deny_read.contains(&path), "missing denyRead {path}");
        let dead = format!("../.loom/work/{name}");
        assert!(!config.deny_read.contains(&dead), "dead denyRead {dead}");
    }
}

#[test]
fn test_default_deny_write_contains_worktree_escape_patterns() {
    let config = FilesystemConfig::default();

    // Verify worktree escape patterns are in deny_write
    assert!(
        config.deny_write.contains(&"../../**".to_string()),
        "deny_write should contain ../../** to prevent parent escape"
    );
}

#[test]
fn test_detect_path_escape_parent_traversal() {
    // Two levels up should be detected
    let result = detect_path_escape("../../some/path");
    assert!(
        matches!(result, PathEscapeAttempt::ParentEscape { .. }),
        "../../some/path should be detected as parent escape"
    );

    // Three levels up should be detected
    let result = detect_path_escape("../../../some/path");
    assert!(
        matches!(result, PathEscapeAttempt::ParentEscape { .. }),
        "../../../some/path should be detected as parent escape"
    );

    // One level up should be detected
    let result = detect_path_escape("../sibling");
    assert!(
        matches!(result, PathEscapeAttempt::ParentEscape { .. }),
        "../sibling should be detected as parent escape"
    );

    // Mid-path traversal should be detected
    let result = detect_path_escape("some/path/../../../escape");
    assert!(
        matches!(result, PathEscapeAttempt::ParentEscape { .. }),
        "Mid-path traversal should be detected"
    );

    // A bare parent component grants the parent as surely as a longer path
    for path in ["..", "dir/.."] {
        assert!(
            matches!(
                detect_path_escape(path),
                PathEscapeAttempt::ParentEscape { .. }
            ),
            "{path} should be detected as parent escape"
        );
    }

    // Dots that are part of a name are no traversal
    assert_eq!(detect_path_escape("v1..2/x"), PathEscapeAttempt::Safe);
}

#[test]
fn test_detect_path_escape_worktree_access() {
    // Direct worktree access attempt
    let result = detect_path_escape("../.worktrees/other-stage");
    assert!(
        matches!(result, PathEscapeAttempt::WorktreeAccess { .. }),
        "../.worktrees access should be detected"
    );

    // Nested worktree access
    let result = detect_path_escape("../../.worktrees/stage/src");
    assert!(
        matches!(result, PathEscapeAttempt::WorktreeAccess { .. }),
        "../../.worktrees access should be detected"
    );
}

#[test]
fn test_detect_path_escape_safe_paths() {
    // Normal relative paths are safe
    assert_eq!(detect_path_escape("src/main.rs"), PathEscapeAttempt::Safe);
    assert_eq!(detect_path_escape("./src/main.rs"), PathEscapeAttempt::Safe);
    assert_eq!(detect_path_escape("tests/unit/"), PathEscapeAttempt::Safe);

    // System paths are safe
    assert_eq!(detect_path_escape("/tmp/cache"), PathEscapeAttempt::Safe);
    assert_eq!(detect_path_escape("/dev/null"), PathEscapeAttempt::Safe);
}

#[test]
fn test_sandbox_enabled_by_default() {
    let config = SandboxConfig::default();
    assert!(config.enabled, "Sandbox should be enabled by default");
    assert!(
        default_merged().enabled,
        "Merged config should have sandbox enabled"
    );
}

#[test]
fn an_authored_grant_for_another_docs_root_does_not_lift_the_knowledge_deny() {
    let mut plan = SandboxConfig::default();
    plan.filesystem.allow_write = vec!["doc/loom/knowledge/**".to_string()];

    let merged = merge_config(
        &plan,
        &StageSandboxConfig::default(),
        StageType::Standard,
        &DocsRoot::parse("docs").unwrap(),
    );

    // The emitters drop a knowledge deny from any config this accepts.
    assert!(!grants_knowledge_write(&merged), "{:?}", merged.filesystem);
    assert_eq!(knowledge_denies(&merged), ["docs/loom/knowledge"]);
}
