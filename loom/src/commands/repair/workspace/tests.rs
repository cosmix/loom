use std::cell::RefCell;
use std::fs;
use std::rc::Rc;

use super::*;

#[test]
fn workspace_repair_returns_nothing_for_a_clean_workspace() {
    let root = tempfile::tempdir().unwrap();

    let applied = repair_workspace_from(root.path(), Vec::new()).unwrap();

    assert!(applied.is_empty());
}

#[test]
fn workspace_repair_adds_the_missing_gitignore_entries() {
    let root = tempfile::tempdir().unwrap();
    let issues = vec![
        DetectedIssue {
            action: RepairAction::Workspace(WorkspaceFix::GitignoreWork),
            severity: Severity::Warning,
            description: ".loom/work not found in .gitignore".to_string(),
            fix_description: "Add .loom/work/ and .loom/work to .gitignore".to_string(),
        },
        DetectedIssue {
            action: RepairAction::Workspace(WorkspaceFix::GitignoreWorktrees),
            severity: Severity::Warning,
            description: ".worktrees not found in .gitignore".to_string(),
            fix_description: "Add .worktrees/ and .worktrees to .gitignore".to_string(),
        },
    ];

    let applied = repair_workspace_from(root.path(), issues).unwrap();

    assert_eq!(applied.len(), 2);
    assert!(applied.iter().any(|a| a.description.contains(".loom/work")));
    assert!(applied.iter().any(|a| a.description.contains(".worktrees")));

    let content = fs::read_to_string(root.path().join(".gitignore")).unwrap();
    assert!(content.lines().any(|l| l.trim() == ".loom/work/"));
    assert!(content.lines().any(|l| l.trim() == ".loom/work"));
    assert!(content.lines().any(|l| l.trim() == ".worktrees/"));
    assert!(content.lines().any(|l| l.trim() == ".worktrees"));
}

#[test]
#[cfg(unix)]
fn workspace_repair_removes_a_corrupted_work_symlink() {
    let root = tempfile::tempdir().unwrap();
    let sibling = root.path().join("sibling-target");
    fs::create_dir_all(&sibling).unwrap();
    fs::create_dir_all(root.path().join(".loom")).unwrap();
    std::os::unix::fs::symlink(&sibling, root.path().join(".loom/work")).unwrap();

    assert!(
        crate::fs::work_integrity::validate_work_dir_state(root.path()).is_err(),
        "a main-repo .loom/work symlink must fail validation before the repair"
    );

    let issue = DetectedIssue {
        action: RepairAction::Workspace(WorkspaceFix::WorkSymlink),
        severity: Severity::Critical,
        description: format!(
            ".loom/work is a symlink (-> {}) in main repo",
            sibling.display()
        ),
        fix_description: "Remove the .loom/work symlink and reinitialize".to_string(),
    };

    let applied = repair_workspace_from(root.path(), vec![issue]).unwrap();

    assert_eq!(applied.len(), 1);
    assert!(!root.path().join(".loom/work").exists());
    assert!(!root.path().join(".loom/work").is_symlink());
    assert!(
        crate::fs::work_integrity::validate_work_dir_state(root.path()).is_ok(),
        "the workspace must pass validation once the symlink is healed"
    );
}

#[test]
fn workspace_repair_leaves_the_invalid_work_shape_to_an_explicit_repair() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join(".loom")).unwrap();
    fs::write(root.path().join(".loom/work"), "not a directory").unwrap();

    let issue = DetectedIssue {
        action: RepairAction::Workspace(WorkspaceFix::InvalidWork),
        severity: Severity::Critical,
        description: ".loom/work exists but is neither directory nor symlink".to_string(),
        fix_description: "Remove .loom/work and reinitialize".to_string(),
    };

    let applied = repair_workspace_from(root.path(), vec![issue]).unwrap();

    assert!(
        applied.is_empty(),
        "an invalid work shape must be left to an explicit `loom repair --fix`"
    );
    assert!(root.path().join(".loom/work").exists());
}

#[test]
fn workspace_repair_leaves_home_and_state_fixes_to_an_explicit_repair() {
    let root = tempfile::tempdir().unwrap();
    let issues = vec![
        DetectedIssue {
            action: RepairAction::OldSkill(root.path().join(".claude/skills/rust")),
            severity: Severity::Warning,
            description: "Old unprefixed skill 'rust' found (superseded by 'loom-rust')"
                .to_string(),
            fix_description: "Remove ~/.claude/skills/rust (loom-rust already installed)"
                .to_string(),
        },
        DetectedIssue {
            action: RepairAction::PhantomMerge("some-stage".into()),
            severity: Severity::Critical,
            description: "Phantom merge: some-stage marked merged but commit not in main"
                .to_string(),
            fix_description:
                "Revert merged flag to false (manual investigation needed for lost work)"
                    .to_string(),
        },
        DetectedIssue {
            action: RepairAction::SkillRefs,
            severity: Severity::Info,
            description: "Settings.json references old-style skill names".to_string(),
            fix_description: "Update skill references from 'name' to 'loom-name' in settings"
                .to_string(),
        },
    ];

    let applied = repair_workspace_from(root.path(), issues).unwrap();

    assert!(
        applied.is_empty(),
        "settings/state fixes must stay with an explicit `loom repair --fix`, got: {applied:?}"
    );
}

#[test]
fn workspace_action_ignores_description_wording() {
    let root = tempfile::tempdir().unwrap();
    let issue = DetectedIssue {
        action: RepairAction::Workspace(WorkspaceFix::GitignoreWorktrees),
        severity: Severity::Warning,
        description: "Completely rewritten wording".into(),
        fix_description: String::new(),
    };
    let applied = repair_workspace_from(root.path(), vec![issue]).unwrap();
    assert_eq!(applied.len(), 1);
    assert!(fs::read_to_string(root.path().join(".gitignore"))
        .unwrap()
        .contains(".worktrees"));
}

#[test]
#[cfg(unix)]
fn workspace_check_does_not_flag_a_worktrees_symlink_as_corruption() {
    let tmp = tempfile::tempdir().unwrap();
    let worktree_root = tmp.path().join(".worktrees").join("some-stage");
    fs::create_dir_all(&worktree_root).unwrap();
    let sibling = tmp.path().join("sibling-target");
    fs::create_dir_all(&sibling).unwrap();
    fs::create_dir_all(worktree_root.join(".loom")).unwrap();
    std::os::unix::fs::symlink(&sibling, worktree_root.join(".loom/work")).unwrap();

    let issues = check(&worktree_root);
    assert!(
        !issues
            .iter()
            .any(|i| i.description.contains("is a symlink (->")),
        "a worktree symlink is the correct shape and must not be flagged: {issues:?}"
    );

    // The same symlink shape, at a root NOT under `.worktrees/`, is still
    // corruption - proves the guard discriminates rather than disabling the
    // check outright.
    let main_repo_root = tmp.path().join("main-repo");
    fs::create_dir_all(main_repo_root.join(".loom")).unwrap();
    std::os::unix::fs::symlink(&sibling, main_repo_root.join(".loom/work")).unwrap();

    let issues = check(&main_repo_root);
    assert!(
        issues
            .iter()
            .any(|i| i.description.contains("is a symlink (->")),
        "a main-repo symlink must still be flagged: {issues:?}"
    );
}

#[test]
#[cfg(unix)]
#[serial_test::serial]
fn workspace_repair_leaves_a_worktree_symlink_in_place() {
    // `repair_workspace` scans the whole worktree for issues, and this bare
    // temp dir has no `.claude/settings.json` — so besides the symlink under
    // test it also trips `WorkspaceFix::HooksAndSettings`/`HookScripts`,
    // whose `apply` calls the bare `install_loom_hooks()`/`install_codex_hooks()`
    // (see the comment on `fix_hooks_with_runs_install_then_permissions_then_rebuild_in_order`
    // below: there is no hermetic seam through `repair_workspace` for those
    // writers). Redirecting `HOME` for the test's duration is the only way to
    // keep that unavoidable write off the real `~/.claude` and `~/.codex`.
    let fake_home = tempfile::tempdir().unwrap();
    let _home_guard = HomeGuard::set(fake_home.path());

    let tmp = tempfile::tempdir().unwrap();
    let worktree_root = tmp.path().join(".worktrees").join("some-stage");
    fs::create_dir_all(&worktree_root).unwrap();
    let sibling = tmp.path().join("sibling-target");
    fs::create_dir_all(&sibling).unwrap();
    fs::create_dir_all(worktree_root.join(".loom")).unwrap();
    std::os::unix::fs::symlink(&sibling, worktree_root.join(".loom/work")).unwrap();

    let applied = repair_workspace(&worktree_root).unwrap();

    assert!(
        !applied
            .iter()
            .any(|a| a.description.contains("is a symlink (->")),
        "a worktree symlink must not be repaired away: {applied:?}"
    );
    assert!(
        worktree_root.join(".loom/work").is_symlink(),
        "the worktree symlink must survive repair"
    );
}

/// `WorkspaceFix::HooksAndSettings::apply` dispatches to `hooks::fix_hooks`,
/// which is not directly observable from here: both its `verbose` branches
/// call `install_loom_hooks()` unconditionally, which writes to the real
/// `~/.claude/hooks/loom/` regardless of `repo_root` — there is no hermetic
/// way to call `WorkspaceFix::HooksAndSettings.apply(root, false)` and assert
/// it touched nothing outside `root`, since it always does. What IS provable
/// without touching the real home directory is `fix_hooks_with`'s own
/// contract (install, then permissions, then rebuild, then agy, in that order) via
/// recording closures — this is the same seam `hook_repair_propagates_skill_index_write_failure`
/// in `repair/tests.rs` exercises, just asserting order instead of failure
/// propagation.
#[test]
fn fix_hooks_with_runs_install_then_permissions_then_rebuild_then_agy() {
    let root = tempfile::tempdir().unwrap();
    let calls: Rc<RefCell<Vec<&'static str>>> = Rc::new(RefCell::new(Vec::new()));

    let install_calls = Rc::clone(&calls);
    let permissions_calls = Rc::clone(&calls);
    let rebuild_calls = Rc::clone(&calls);
    let agy_calls = Rc::clone(&calls);

    crate::commands::repair::hooks::fix_hooks_with(
        root.path(),
        move || {
            install_calls.borrow_mut().push("install");
            Ok(())
        },
        move |_repo_root| {
            permissions_calls.borrow_mut().push("permissions");
            Ok(())
        },
        move || {
            rebuild_calls.borrow_mut().push("rebuild");
            Ok(())
        },
        move || {
            agy_calls.borrow_mut().push("agy");
            Ok(())
        },
    )
    .unwrap();

    assert_eq!(
        *calls.borrow(),
        vec!["install", "permissions", "rebuild", "agy"]
    );
}

/// Pins `HOME` for a test's duration and restores whatever value (or
/// absence) it had beforehand on drop. Mirrors the same-purpose
/// `EnvVarGuard` in `completions/install/tests.rs` and `fs::permissions::trust`'s
/// `with_test_home`, both private to their own modules.
#[cfg(unix)]
struct HomeGuard {
    original: Option<std::ffi::OsString>,
}

#[cfg(unix)]
impl HomeGuard {
    fn set(home: &std::path::Path) -> Self {
        let original = std::env::var_os("HOME");
        std::env::set_var("HOME", home);
        Self { original }
    }
}

#[cfg(unix)]
impl Drop for HomeGuard {
    fn drop(&mut self) {
        match &self.original {
            Some(value) => std::env::set_var("HOME", value),
            None => std::env::remove_var("HOME"),
        }
    }
}

#[cfg(unix)]
#[test]
fn fix_invalid_work_removes_a_socket() {
    let root = tempfile::tempdir().unwrap();
    let loom = root.path().join(".loom");
    fs::create_dir_all(&loom).unwrap();
    let socket = loom.join("work");
    if crate::process::sandbox_probe::skip_without_unix_socket(
        "fix_invalid_work_removes_a_socket",
        &socket,
    ) {
        return;
    }
    drop(std::os::unix::net::UnixListener::bind(&socket).unwrap());

    fix_invalid_work(root.path()).unwrap();

    assert!(fs::symlink_metadata(&socket).is_err());
}

#[test]
fn fix_invalid_work_refuses_a_directory_swapped_in_after_the_check() {
    let root = tempfile::tempdir().unwrap();
    let work = root.path().join(".loom").join("work");
    fs::create_dir_all(work.join("stages")).unwrap();
    fs::write(work.join("stages/stage-1.md"), "stage state").unwrap();

    let error = fix_invalid_work(root.path()).unwrap_err().to_string();

    assert!(error.contains("is a directory now"), "{error}");
    assert_eq!(
        fs::read_to_string(work.join("stages/stage-1.md")).unwrap(),
        "stage state"
    );
}
