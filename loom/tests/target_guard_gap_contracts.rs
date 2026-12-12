//! Contracts for the Target Guard's unattested-gap rule: any commit between the
//! accepted tip and the observed tip that no attested step covers is held,
//! whatever its paths or net diff, while control paths are judged on the net
//! endpoint diff only.
//!
//! Every git command here runs with the user's and system's config shut out
//! and `LOOM_SESSION_ID` removed, so the installed hook attests each move made
//! with hooks on; a move made with `core.hooksPath=/dev/null` is unattested.

#[path = "test_support/mod.rs"]
mod test_support;

use loom::git::hooks::{install_reference_transaction_hook, HookInstall};
use loom::git::target_guard::{attestation_mode, check, AttestationMode, GuardState, HoldReason};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

use test_support::git_repo::{git, TestRepo};

/// A repository on `main` with one README commit, `.loom/` and `.worktrees/`
/// excluded, the state directory `root/.loom/work` created, the
/// reference-transaction hook installed with attestation active, and one
/// check that records the tip. Returns the recorded tip.
fn fixture() -> (TempDir, PathBuf, PathBuf, String) {
    let dir = TempDir::new().unwrap();
    let root = dir.path().canonicalize().unwrap();
    TestRepo::builder()
        .identity("t", "t@t.com")
        .no_seed()
        .init_in(&root);
    std::fs::write(root.join(".git/info/exclude"), ".loom/\n.worktrees/\n").unwrap();
    add(&root, "README.md", false);
    let work = root.join(".loom/work");
    test_support::write_main_checkout_identity(&root, &work);
    let installed = install_reference_transaction_hook(&root).unwrap();
    assert_eq!(installed, HookInstall::Installed);
    assert_eq!(
        attestation_mode(&root, &work),
        AttestationMode::Active,
        "attestation must be on"
    );
    let a = tip(&root);
    assert_eq!(
        check_now(&root, &work),
        GuardState::Clear {
            accepted: a.clone()
        }
    );
    (dir, root, work, a)
}

fn commit_args(hooks_off: bool, message: &str) -> Vec<String> {
    let mut args: Vec<String> = Vec::new();
    if hooks_off {
        args.extend(["-c".into(), "core.hooksPath=/dev/null".into()]);
    }
    args.extend(["commit".into(), "-m".into(), message.into()]);
    args
}

fn run_commit(root: &Path, hooks_off: bool, message: &str) -> String {
    let args = commit_args(hooks_off, message);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    git(root, &refs);
    tip(root)
}

/// Commit a new file at `path` on `main`; `hooks_off` skips every hook.
fn add(root: &Path, path: &str, hooks_off: bool) -> String {
    let file = root.join(path);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, path).unwrap();
    git(root, &["add", path]);
    run_commit(root, hooks_off, &format!("add {path}"))
}

/// Commit the removal of `path` on `main`; `hooks_off` skips every hook.
fn remove(root: &Path, path: &str, hooks_off: bool) -> String {
    git(root, &["rm", "-q", path]);
    run_commit(root, hooks_off, &format!("remove {path}"))
}

fn tip(root: &Path) -> String {
    git(root, &["rev-parse", "refs/heads/main"])
}

fn tree(root: &Path, commit: &str) -> String {
    git(root, &["rev-parse", &format!("{commit}^{{tree}}")])
}

fn check_now(root: &Path, work: &Path) -> GuardState {
    check(root, work, "main")
        .unwrap()
        .expect("no other merge lock holder")
}

fn reasons(state: GuardState) -> Vec<HoldReason> {
    match state {
        GuardState::Held(hold) => hold.reasons,
        other => panic!("expected a hold, got {other:?}"),
    }
}

#[test]
fn knowledge_only_unattested_gap_is_held() {
    let (_dir, root, work, _a) = fixture();
    add(&root, "doc/loom/knowledge/x.md", true);
    let reasons = reasons(check_now(&root, &work));
    let named = reasons.iter().any(|r| {
        matches!(r, HoldReason::Unattested { paths, .. }
            if paths.iter().any(|p| p == "doc/loom/knowledge/x.md"))
    });
    assert!(
        named,
        "an unattested knowledge-only commit must be held as Unattested naming its path: {reasons:?}"
    );
}

#[test]
fn revert_pair_held_when_unattested_clear_when_attested() {
    let (_dir, root, work, a) = fixture();

    // Phase 1: an attested add and revert of a control path leaves the net
    // endpoint diff empty, so the guard accepts the new tip.
    add(&root, ".claude/settings.json", false);
    let d = remove(&root, ".claude/settings.json", false);
    assert_eq!(tree(&root, &d), tree(&root, &a));
    assert_eq!(
        check_now(&root, &work),
        GuardState::Clear { accepted: d },
        "an attested control touch-and-revert must stay clear"
    );

    // Phase 2: the same shape made with hooks off is an unattested gap with
    // no net path change, and must still be held.
    add(&root, "src/a.rs", true);
    let f = remove(&root, "src/a.rs", true);
    assert_eq!(tree(&root, &f), tree(&root, &a));
    let reasons = reasons(check_now(&root, &work));
    assert!(
        reasons
            .iter()
            .any(|r| matches!(r, HoldReason::Unattested { .. })),
        "an unattested add-and-revert must be held as Unattested: {reasons:?}"
    );
}
