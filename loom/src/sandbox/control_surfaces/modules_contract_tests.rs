//! Contract `absent-modules-directory-is-denied`: a stage session may not
//! write the submodules' git directories (`<common dir>/modules`), in either
//! deny layer, even in a repository that has never had a submodule. A session
//! that could create `modules/<name>/config` would choose a command the
//! operator's next git runs.

use tempfile::TempDir;

use super::session_denies::{session_denies, DenyInputs};
use crate::verify::contracts::test_support::contract_worktree;

#[test]
fn absent_modules_directory_is_denied() {
    let tmp = TempDir::new().unwrap();
    let repo = tmp.path().canonicalize().unwrap().join("repo");
    let worktree = contract_worktree(&repo, "s1");
    let modules = repo.join(".git").join("modules");
    assert!(
        std::fs::symlink_metadata(&modules).is_err(),
        "the fixture must start without {}",
        modules.display()
    );

    let denies = session_denies(&DenyInputs {
        repo_root: &repo,
        state_root: &repo.join(".loom").join("work"),
        worktree: Some(&worktree),
        executable_dirs: &[],
        writable_roots: &[],
    })
    .unwrap();

    let path = modules.to_str().unwrap();
    assert!(
        denies.deny_write.iter().any(|entry| entry == path),
        "commands may write {path}: {:?}",
        denies.deny_write
    );
    let rule = format!("Edit(/{path}/**)");
    assert!(
        denies.edit.contains(&rule),
        "the file tools may write {path}: {:?}",
        denies.edit
    );
    assert!(
        modules.is_dir(),
        "{path} is denied but does not exist, so the sandbox leaves a placeholder there"
    );
}
