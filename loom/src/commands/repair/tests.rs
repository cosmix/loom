use std::fs;

use super::daemon_checks::is_loom_run_cmdline;
use super::hooks::fix_hooks_with;
use super::workspace::fix_gitignore_work;
use super::*;
use crate::fs::work_integrity::is_work_dir_git_ignored;

#[test]
fn hook_repair_propagates_skill_index_write_failure() {
    let root = tempfile::tempdir().unwrap();
    let error = fix_hooks_with(
        root.path(),
        || Ok(()),
        |_| Ok(()),
        || anyhow::bail!("simulated skill-index write failure"),
        || Ok(()),
    )
    .expect_err("a failed skill-index rebuild must fail the repair action");

    assert!(error
        .to_string()
        .contains("simulated skill-index write failure"));
}

/// A main-repo `.claude/settings.local.json` still holding the sandbox block
/// loom used to write there (every session's capsule carries the sandbox
/// now) is reported and stripped, the rest of the file kept. Drive the real
/// check-then-fix path.
#[test]
#[serial_test::serial]
fn repair_strips_a_sandbox_block_from_the_main_settings_file() {
    let root = tempfile::tempdir().unwrap();
    let claude_dir = root.path().join(".claude");
    fs::create_dir_all(&claude_dir).unwrap();
    fs::write(
        claude_dir.join("settings.local.json"),
        serde_json::json!({
            "hooks": { "PreToolUse": [] },
            "env": { "CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS": "1" },
            "sandbox": { "filesystem": { "denyRead": ["~/.ssh/**"] } }
        })
        .to_string(),
    )
    .unwrap();

    let issue = check_all_issues(root.path())
        .into_iter()
        .find(|issue| issue.description.starts_with("Loom-written keys in"))
        .expect("a sandbox block in the main settings file must be reported as an issue");

    assert!(
        fix_issue(root.path(), &issue).unwrap(),
        "the issue must be claimed by a fix branch, not silently skipped"
    );
    let fixed: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(claude_dir.join("settings.local.json")).unwrap())
            .unwrap();
    assert!(fixed.get("sandbox").is_none(), "{fixed}");
    assert_eq!(fixed["env"]["CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS"], "1");

    // And the repo is then clean on a re-check.
    assert!(!check_all_issues(root.path())
        .iter()
        .any(|issue| issue.description.starts_with("Loom-written keys in")));
}

/// A settings file written before the knowledge-directory sandbox grant
/// existed can carry `permissions.deny` entries for it in either the
/// enforced `Edit(...)` form or the inert-but-OS-leaking `Write(...)` form.
/// Drive the real check-then-fix path and confirm regeneration leaves
/// neither form behind.
#[test]
#[serial_test::serial]
fn repair_fixes_a_stale_knowledge_directory_deny() {
    let root = tempfile::tempdir().unwrap();
    let claude_dir = root.path().join(".claude");
    fs::create_dir_all(&claude_dir).unwrap();
    fs::write(
        claude_dir.join("settings.local.json"),
        serde_json::json!({
            "hooks": { "PreToolUse": [] },
            "env": { "CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS": "1" },
            "permissions": {
                "deny": [
                    "Edit(doc/loom/knowledge/**)",
                    "Write(doc/loom/knowledge/**)"
                ]
            }
        })
        .to_string(),
    )
    .unwrap();

    let issue = check_all_issues(root.path())
        .into_iter()
        .find(|issue| issue.description.contains("Stale knowledge-directory deny"))
        .expect("the stale knowledge-directory deny must be reported as an issue");

    assert!(
        fix_issue(root.path(), &issue).unwrap(),
        "the issue must be claimed by a fix branch, not silently skipped"
    );

    let regenerated: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(claude_dir.join("settings.local.json")).unwrap())
            .unwrap();
    let deny: Vec<&str> = regenerated["permissions"]["deny"]
        .as_array()
        .map(|arr| arr.iter().filter_map(|v| v.as_str()).collect())
        .unwrap_or_default();
    assert!(
        !deny.iter().any(|p| p.contains("doc/loom/knowledge")),
        "neither deny form may survive regeneration, got: {deny:?}"
    );

    // And the repo is then clean on a re-check.
    assert!(!check_all_issues(root.path())
        .iter()
        .any(|issue| issue.description.contains("Stale knowledge-directory deny")));
}

/// The stale-deny match is root-agnostic: in a `docs` repo, a rule naming the
/// old `doc` root and one naming `docs` are both stripped, an unrelated rule
/// stays.
#[test]
fn repair_strips_knowledge_denies_naming_any_docs_root() {
    let root = tempfile::tempdir().unwrap();
    let claude_dir = root.path().join(".claude");
    fs::create_dir_all(&claude_dir).unwrap();
    fs::create_dir_all(root.path().join("docs/loom/knowledge")).unwrap();
    fs::write(root.path().join("docs/loom/knowledge/INDEX.md"), "").unwrap();
    let path = claude_dir.join("settings.local.json");
    fs::write(
        &path,
        serde_json::json!({
            "permissions": { "deny": [
                "Write(doc/loom/knowledge/**)",
                "Edit(docs/loom/knowledge/**)",
                "Edit(docs/loom/knowledge)",
                "Edit(docs/plans/**)"
            ] }
        })
        .to_string(),
    )
    .unwrap();

    sandbox_settings::fix_sandbox_settings(root.path()).unwrap();

    let after: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(
        after["permissions"]["deny"],
        serde_json::json!(["Edit(docs/plans/**)"])
    );
}

/// Worktree repair strips stale knowledge denies while preserving a plan's
/// permission and filesystem grants for the build cache.
#[test]
#[serial_test::serial]
fn repair_fixes_a_stale_knowledge_directory_deny_in_a_worktree() {
    let root = tempfile::tempdir().unwrap();
    let worktree_claude_dir = root.path().join(".worktrees/build-api/.claude");
    fs::create_dir_all(&worktree_claude_dir).unwrap();
    fs::write(
        worktree_claude_dir.join("settings.local.json"),
        serde_json::json!({
            "permissions": {
                "allow": ["Edit(~/build-cache/**)"],
                "deny": [
                    "Edit(doc/loom/knowledge/**)",
                    "Write(doc/loom/knowledge/**)"
                ]
            },
            "sandbox": {
                "filesystem": {
                    "allowWrite": ["~/build-cache"]
                }
            }
        })
        .to_string(),
    )
    .unwrap();

    let issue = check_all_issues(root.path())
        .into_iter()
        .find(|issue| {
            issue.description.contains("Stale knowledge-directory deny")
                && issue.description.contains("build-api")
        })
        .expect("the worktree's stale deny must be reported as an issue, naming its path");

    assert!(fix_issue(root.path(), &issue).unwrap());

    let fixed: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(worktree_claude_dir.join("settings.local.json")).unwrap(),
    )
    .unwrap();
    let deny: Vec<&str> = fixed["permissions"]["deny"]
        .as_array()
        .map(|arr| arr.iter().filter_map(|v| v.as_str()).collect())
        .unwrap_or_default();
    assert!(
        !deny.iter().any(|p| p.contains("doc/loom/knowledge")),
        "neither stale deny form may survive the fix, got: {deny:?}"
    );

    // The plan grants this directory through both settings layers.
    // Regenerating default settings would discard both grants.
    assert_eq!(
        fixed["permissions"]["allow"],
        serde_json::json!(["Edit(~/build-cache/**)"]),
        "an unrelated permissions.allow entry must survive the fix, got: {:?}",
        fixed["permissions"]["allow"]
    );
    assert_eq!(
        fixed["sandbox"]["filesystem"]["allowWrite"],
        serde_json::json!(["~/build-cache"]),
        "the stage's own sandbox.filesystem.allowWrite must survive the fix, got: {:?}",
        fixed["sandbox"]["filesystem"]["allowWrite"]
    );
}

#[test]
fn loom_run_cmdline_matches_plain_and_pathed() {
    assert!(is_loom_run_cmdline("loom run"));
    assert!(is_loom_run_cmdline("loom run --watch --max-parallel 4"));
    assert!(is_loom_run_cmdline("/usr/local/bin/loom run"));
    assert!(is_loom_run_cmdline(
        "/home/u/.cargo/bin/loom run --no-merge"
    ));
}

#[test]
fn loom_run_cmdline_rejects_non_run_and_unrelated() {
    assert!(!is_loom_run_cmdline("loom status"));
    assert!(!is_loom_run_cmdline("loom stop"));
    assert!(!is_loom_run_cmdline("loom"));
    assert!(!is_loom_run_cmdline("vim loom/src/commands/run/mod.rs"));
    assert!(!is_loom_run_cmdline("cargo run -- loom"));
    assert!(!is_loom_run_cmdline("loomx run"));
    assert!(!is_loom_run_cmdline(""));
}

/// `check_work_dir_state` inspects `.loom/work`; both of its fixers must delete
/// THAT path and leave a project directory named `.work` untouched.
///
/// Also pins the dispatcher: `fix_issue` selects the fixer by substring-matching
/// `issue.description`, so a description that stops naming `.loom/work` (or a
/// needle that stops matching it) silently disables the fix.
#[test]
fn fix_invalid_work_deletes_the_corrupted_path_not_a_dot_work_directory() {
    let root = tempfile::tempdir().unwrap();

    // Ordinary project content that must survive untouched.
    let dot_work = root.path().join(".work");
    fs::create_dir_all(dot_work.join("stages")).unwrap();
    fs::write(dot_work.join("stages/stage-1.md"), "stage state").unwrap();

    // The corruption: .loom/work exists but is neither directory nor symlink.
    fs::create_dir_all(root.path().join(".loom")).unwrap();
    fs::write(root.path().join(".loom/work"), "not a directory").unwrap();

    let issue = check_all_issues(root.path())
        .into_iter()
        .find(|issue| issue.description.contains("neither directory nor symlink"))
        .expect("a corrupted .loom/work must be reported as an issue");

    assert!(
        fix_issue(root.path(), &issue).unwrap(),
        "the corrupted-state issue must be claimed by a fix branch, not silently skipped"
    );

    assert!(
        !root.path().join(".loom/work").exists(),
        "the corrupted .loom/work must be gone"
    );
    assert!(dot_work.is_dir(), "the .work directory must survive");
    assert_eq!(
        fs::read_to_string(dot_work.join("stages/stage-1.md")).unwrap(),
        "stage state",
        "the .work directory's contents must survive"
    );
}

/// The symlink fixer has the same path obligation, and the same
/// description-to-needle coupling.
#[test]
#[cfg(unix)]
fn fix_work_symlink_removes_the_nested_symlink_not_a_dot_work_directory() {
    let root = tempfile::tempdir().unwrap();

    let dot_work = root.path().join(".work");
    fs::create_dir_all(dot_work.join("sessions")).unwrap();
    fs::write(dot_work.join("sessions/session-1.md"), "session state").unwrap();

    // The corruption a committed worktree symlink leaves behind in the main repo.
    fs::create_dir_all(root.path().join(".loom")).unwrap();
    std::os::unix::fs::symlink("../../../.loom/work", root.path().join(".loom/work")).unwrap();

    let issue = check_all_issues(root.path())
        .into_iter()
        .find(|issue| issue.description.contains("is a symlink"))
        .expect("a .loom/work symlink in the main repo must be reported as an issue");

    assert!(
        fix_issue(root.path(), &issue).unwrap(),
        "the symlink issue must be claimed by a fix branch, not silently skipped"
    );

    assert!(
        !root.path().join(".loom/work").is_symlink(),
        "the .loom/work symlink must be gone"
    );
    assert!(dot_work.is_dir(), "the .work directory must survive");
}

/// One fix pass satisfies the check that raised the issue.
#[test]
fn fix_gitignore_work_converges_in_one_pass() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join(".loom").join("work")).unwrap();
    fs::write(root.path().join(".gitignore"), "node_modules/\n").unwrap();

    assert!(!is_work_dir_git_ignored(root.path()));

    fix_gitignore_work(root.path()).unwrap();

    assert!(is_work_dir_git_ignored(root.path()));
    let content = fs::read_to_string(root.path().join(".gitignore")).unwrap();
    assert!(content.lines().any(|l| l.trim() == ".loom/work/"));
    assert!(content.lines().any(|l| l.trim() == ".loom/work"));
}

#[test]
fn fix_gitignore_work_does_not_duplicate_existing_lines() {
    // Only the bare `.loom/work` line is present already; the fixer must add
    // the missing `.loom/work/` line without duplicating the one that's there.
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join(".loom").join("work")).unwrap();
    fs::write(root.path().join(".gitignore"), ".loom/work\n").unwrap();

    fix_gitignore_work(root.path()).unwrap();

    let content = fs::read_to_string(root.path().join(".gitignore")).unwrap();
    assert_eq!(
        content.lines().filter(|l| l.trim() == ".loom/work").count(),
        1,
        "the already-present line must not be duplicated"
    );
    assert_eq!(
        content
            .lines()
            .filter(|l| l.trim() == ".loom/work/")
            .count(),
        1,
        "the missing line must be added exactly once"
    );
}

#[test]
fn fix_issue_routes_nested_gitignore_description_to_work_gitignore_fixer() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join(".loom").join("work")).unwrap();
    fs::write(root.path().join(".gitignore"), "node_modules/\n").unwrap();

    let issue = check_all_issues(root.path())
        .into_iter()
        .find(|issue| {
            issue.description.starts_with(".loom/work ")
                && issue.description.contains("not found in .gitignore")
        })
        .expect("a nested .loom/work missing from .gitignore must be reported as an issue");

    assert!(fix_issue(root.path(), &issue).unwrap());
    assert!(is_work_dir_git_ignored(root.path()));
}

/// The needle guarding the work-gitignore fixer must not swallow the
/// `.worktrees` issue: `.worktrees` starts with the same five characters as
/// `.work`, so a careless needle here would route it to the wrong fixer.
#[test]
fn fix_issue_does_not_route_worktrees_issue_to_work_gitignore_fixer() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join(".loom").join("work")).unwrap();
    fs::write(root.path().join(".gitignore"), "node_modules/\n").unwrap();

    let issue = check_all_issues(root.path())
        .into_iter()
        .find(|issue| issue.description == ".worktrees not found in .gitignore")
        .expect(".worktrees must be reported as missing from .gitignore");

    assert!(fix_issue(root.path(), &issue).unwrap());

    let content = fs::read_to_string(root.path().join(".gitignore")).unwrap();
    assert!(content.lines().any(|l| l.trim() == ".worktrees/"));
    assert!(content.lines().any(|l| l.trim() == ".worktrees"));
    assert!(
        !content
            .lines()
            .any(|l| l.trim() == ".loom/work/" || l.trim() == ".loom/work"),
        "the .worktrees issue must not be routed to the work-gitignore fixer"
    );
}

/// The user's own agy hooks file cannot be read: the Claude settings are still
/// repaired, and the repair still fails.
#[test]
#[serial_test::serial]
fn a_malformed_agy_hooks_file_does_not_block_the_other_repairs() {
    let home = tempfile::tempdir().unwrap();
    let root = tempfile::tempdir().unwrap();
    let _env = crate::assets::install::test_env::InstallRootsEnv::isolate(home.path());
    let gemini = home.path().join(".gemini");
    fs::create_dir_all(gemini.join("antigravity-cli")).unwrap();
    fs::create_dir_all(gemini.join("config")).unwrap();
    fs::write(gemini.join("config/hooks.json"), "{not json").unwrap();

    let error = super::hooks::fix_hooks(root.path(), false).unwrap_err();

    assert!(format!("{error:#}").contains("hooks.json"), "{error:#}");
    assert!(root.path().join(".claude/settings.json").is_file());
}
