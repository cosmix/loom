//! Unit tests for `session_denies.rs`: the capsule's write denies and the
//! ancestor-of-a-writable-root skip, split out of that module (CLAUDE.md
//! Rule 17 keeps a file under the 400-line ceiling).

use super::*;
use tempfile::TempDir;

const NESTED: &str = "/repo/.loom/work";

fn denies_for(state_root: &str, executable_dirs: &[PathBuf]) -> Result<SessionDenies> {
    session_denies(&DenyInputs {
        repo_root: Path::new("/repo"),
        state_root: Path::new(state_root),
        worktree: None,
        executable_dirs,
        writable_roots: &[],
    })
}

pub(super) fn has(list: &[String], item: &str) -> bool {
    list.iter().any(|entry| entry == item)
}

#[test]
fn claude_code_temporary_directory_stays_writable() {
    // Claude Code's Bash wrapper writes its cwd file under this directory, so
    // a deny covering it makes every sandboxed command exit 1.
    let denies = denies_for(NESTED, &[]).unwrap();
    let root = format!("/tmp/claude-{}", crate::fs::safe_read::effective_uid());
    for covering in ["/tmp", root.as_str()] {
        assert!(!has(&denies.deny_write, covering), "{denies:?}");
        let rule = format!("Edit(/{covering}/**)");
        assert!(!has(&denies.edit, &rule), "{denies:?}");
    }
}

#[test]
fn both_layers_deny_writes_to_the_plugins_directory() {
    let denies = denies_for(NESTED, &[]).unwrap();
    assert!(has(&denies.deny_write, "~/.claude/plugins"));
    assert!(has(&denies.edit, "Edit(~/.claude/plugins/**)"));
}

#[test]
fn executable_dirs_are_denied_once_in_both_layers() {
    let dirs = [
        PathBuf::from("/opt/hooks"),
        PathBuf::from("/home/op/.local/bin"),
        PathBuf::from("/opt/hooks"),
    ];
    let denies = denies_for(NESTED, &dirs).unwrap();
    let count = |path: &str| denies.deny_write.iter().filter(|p| *p == path).count();
    assert_eq!(count("/opt/hooks"), 1, "{denies:?}");
    assert_eq!(count("/home/op/.local/bin"), 1, "{denies:?}");
    assert!(has(&denies.edit, "Edit(//opt/hooks/**)"), "{denies:?}");
    assert!(has(&denies.edit, "Edit(//home/op/.local/bin/**)"));
}

#[test]
fn an_executable_dir_that_is_an_ancestor_of_the_repo_root_is_not_denied() {
    // `~/src` on `PATH` with the repo checked out at `~/src/loom` is
    // exactly this shape: a PATH coincidence must not deny the whole
    // ancestor tree, the checkout included.
    let ancestor_of_repo = PathBuf::from("/home/op/src");
    let repo_root = PathBuf::from("/home/op/src/repo");
    let unrelated = PathBuf::from("/opt/hooks");

    let denies = session_denies(&DenyInputs {
        repo_root: &repo_root,
        state_root: &repo_root.join(".loom").join("work"),
        worktree: None,
        executable_dirs: &[ancestor_of_repo.clone(), unrelated.clone()],
        writable_roots: &[],
    })
    .unwrap();

    assert!(
        !has(&denies.deny_write, ancestor_of_repo.to_str().unwrap()),
        "{denies:?}"
    );
    assert!(
        !has(&denies.edit, "Edit(//home/op/src/**)"),
        "an ancestor of the repo root must not become a deny, {denies:?}"
    );
    assert!(
        has(&denies.deny_write, unrelated.to_str().unwrap()),
        "an unrelated operator directory must still be denied, {denies:?}"
    );
    assert!(has(&denies.edit, "Edit(//opt/hooks/**)"), "{denies:?}");
}

#[test]
fn an_executable_dir_equal_to_the_repo_root_or_an_ancestor_of_the_worktree_is_not_denied() {
    let repo_root = PathBuf::from("/home/op/src/repo");
    let worktree = repo_root.join(".worktrees").join("stage-1");
    let ancestor_of_worktree = repo_root.join(".worktrees");

    let denies = session_denies(&DenyInputs {
        repo_root: &repo_root,
        state_root: &repo_root.join(".loom").join("work"),
        worktree: Some(&worktree),
        executable_dirs: &[repo_root.clone(), ancestor_of_worktree.clone()],
        writable_roots: &[],
    })
    .unwrap();

    for skipped in [&repo_root, &ancestor_of_worktree] {
        assert!(
            !has(&denies.deny_write, skipped.to_str().unwrap()),
            "{skipped:?} must not become a deny, got: {denies:?}"
        );
    }
}

#[test]
fn an_executable_dir_that_is_an_ancestor_of_the_scratch_root_is_not_denied() {
    // `~/.cache/loom-scratch` on `PATH` with the scratch root nested
    // under it is the scratch-root analogue of the repo-root PATH
    // coincidence: it must not deny the whole ancestor tree either.
    let repo_root = PathBuf::from("/home/op/src/repo");
    let scratch_parent = PathBuf::from("/home/op/.cache/loom-scratch");
    let scratch_root = scratch_parent.join("session-1");
    let unrelated = PathBuf::from("/opt/hooks");

    let denies = session_denies(&DenyInputs {
        repo_root: &repo_root,
        state_root: &repo_root.join(".loom").join("work"),
        worktree: None,
        executable_dirs: &[scratch_parent.clone(), unrelated.clone()],
        writable_roots: &[scratch_root],
    })
    .unwrap();

    assert!(
        !has(&denies.deny_write, scratch_parent.to_str().unwrap()),
        "an ancestor of the scratch root must not become a deny, {denies:?}"
    );
    assert!(
        has(&denies.deny_write, unrelated.to_str().unwrap()),
        "an unrelated operator directory must still be denied, {denies:?}"
    );
}

#[test]
fn an_executable_dir_that_is_an_ancestor_of_an_allow_write_grant_is_not_denied() {
    // `~/.cargo` on `PATH` with a granted `~/.cargo/registry` must not
    // deny the grant it sits above.
    let repo_root = PathBuf::from("/home/op/src/repo");
    let grant_parent = PathBuf::from("/home/op/.cargo");
    let grant = grant_parent.join("registry");
    let unrelated = PathBuf::from("/opt/hooks");

    let denies = session_denies(&DenyInputs {
        repo_root: &repo_root,
        state_root: &repo_root.join(".loom").join("work"),
        worktree: None,
        executable_dirs: &[grant_parent.clone(), unrelated.clone()],
        writable_roots: &[grant],
    })
    .unwrap();

    assert!(
        !has(&denies.deny_write, grant_parent.to_str().unwrap()),
        "an ancestor of an allowWrite grant must not become a deny, {denies:?}"
    );
    assert!(
        has(&denies.deny_write, unrelated.to_str().unwrap()),
        "an unrelated operator directory must still be denied, {denies:?}"
    );
}

#[test]
fn the_writable_root_ancestor_check_compares_canonicalized_paths() {
    // The macOS shape this guards: `/tmp` symlinks to `/private/tmp`, so
    // a writable root reported through the alias must still match an
    // executable dir named by its real, canonical path.
    let real = TempDir::new().unwrap();
    let real_root = real.path().canonicalize().unwrap();
    // `canonicalize` requires the path to exist, so the scratch session
    // directory reached through the alias must be real too.
    std::fs::create_dir_all(real_root.join("session-1")).unwrap();
    let alias_parent = TempDir::new().unwrap();
    let alias = alias_parent.path().join("alias");
    std::os::unix::fs::symlink(&real_root, &alias).unwrap();
    let scratch_root = alias.join("session-1");
    let repo_root = PathBuf::from("/home/op/src/repo");

    let denies = session_denies(&DenyInputs {
        repo_root: &repo_root,
        state_root: &repo_root.join(".loom").join("work"),
        worktree: None,
        executable_dirs: std::slice::from_ref(&real_root),
        writable_roots: &[scratch_root],
    })
    .unwrap();

    assert!(
        !has(&denies.deny_write, real_root.to_str().unwrap()),
        "a writable root reached through a symlinked alias must still match \
         its canonical ancestor, {denies:?}"
    );
}

#[test]
fn a_path_no_rule_can_name_literally_refuses_the_spawn() {
    let error = session_denies(&DenyInputs {
        repo_root: Path::new("/src/repo[1]"),
        state_root: Path::new("/src/repo[1]/.loom/work"),
        worktree: None,
        executable_dirs: &[],
        writable_roots: &[],
    })
    .unwrap_err();
    assert!(format!("{error:#}").contains("repo[1]"), "{error:#}");
}

/// A repository with two registered worktrees, `s1` and `s2`.
pub(super) fn repo_with_two_worktrees() -> (TempDir, PathBuf) {
    let tmp = TempDir::new().unwrap();
    let repo = tmp.path().canonicalize().unwrap().join("repo");
    crate::verify::contracts::test_support::contract_worktree(&repo, "s1");
    let added = crate::git::runner::run_git(
        &["worktree", "add", "-q", "-b", "loom/s2", ".worktrees/s2"],
        &repo,
    )
    .unwrap();
    assert!(added.status.success(), "{added:?}");
    (tmp, repo)
}

/// The capsule denies of a session in `repo`, at `worktree` when given.
fn repo_denies(repo: &Path, worktree: Option<&Path>) -> Result<SessionDenies> {
    session_denies(&DenyInputs {
        repo_root: repo,
        state_root: &repo.join(".loom").join("work"),
        worktree,
        executable_dirs: &[],
        writable_roots: &[],
    })
}

/// Both layers deny the directory `path`.
fn denies_dir(denies: &SessionDenies, path: &Path) -> bool {
    let text = path.to_str().unwrap();
    has(&denies.deny_write, text) && has(&denies.edit, &format!("Edit(/{text}/**)"))
}

#[test]
fn worktree_and_checkout_sessions_cannot_write_submodule_configuration() {
    let (_tmp, repo) = repo_with_two_worktrees();
    let modules = repo.join(".git").join("modules");
    let own = repo.join(".worktrees").join("s1");

    for worktree in [Some(own.as_path()), None] {
        let denies = repo_denies(&repo, worktree).unwrap();
        assert!(denies_dir(&denies, &modules), "{worktree:?}: {denies:?}");
    }
}

#[test]
fn an_absent_modules_directory_is_created_then_denied() {
    let (_tmp, repo) = repo_with_two_worktrees();
    let modules = repo.join(".git").join("modules");
    assert!(!modules.exists());

    let denies = repo_denies(&repo, None).unwrap();

    assert!(modules.is_dir(), "a deny must not name an absent path");
    assert!(denies_dir(&denies, &modules), "{denies:?}");
}

/// The sandbox leaves an empty file on the host for a denied path that is
/// absent, and no stage worktree can be created beneath a `.worktrees` file.
#[test]
fn a_checkout_session_finds_every_directory_it_is_denied() {
    for placeholder in [false, true] {
        let repo = crate::test_git::TestRepo::builder().create();
        let dirs = [".worktrees", ".claude"].map(|name| repo.path().join(name));
        for dir in &dirs {
            assert!(!dir.exists());
            if placeholder {
                std::fs::write(dir, "").unwrap();
            }
        }

        let denies = repo_denies(repo.path(), None).unwrap();

        for dir in &dirs {
            assert!(
                dir.is_dir(),
                "{} (placeholder: {placeholder})",
                dir.display()
            );
            assert!(denies_dir(&denies, dir), "{denies:?}");
        }
    }
}

#[test]
fn a_worktree_session_finds_every_directory_it_is_denied() {
    for placeholder in [false, true] {
        let (_tmp, repo) = repo_with_two_worktrees();
        let own = repo.join(".worktrees").join("s1");
        let dirs = [
            own.join(".loom"),
            own.join(".claude"),
            repo.join(".git/hooks"),
        ];
        for dir in &dirs {
            if dir.exists() {
                std::fs::remove_dir_all(dir).unwrap();
            }
            if placeholder {
                std::fs::write(dir, "").unwrap();
            }
        }

        let denies = repo_denies(&repo, Some(&own)).unwrap();

        for dir in &dirs {
            assert!(dir.is_dir(), "{} ({placeholder})", dir.display());
            assert!(has(&denies.deny_write, dir.to_str().unwrap()), "{denies:?}");
        }
    }
}

#[test]
fn a_checkout_session_keeps_a_file_with_content_and_a_linked_directory() {
    let repo = crate::test_git::TestRepo::builder().create();
    let target = TempDir::new().unwrap();
    let (worktrees, claude) = (repo.path().join(".worktrees"), repo.path().join(".claude"));
    std::fs::write(&worktrees, "a file").unwrap();
    std::os::unix::fs::symlink(target.path(), &claude).unwrap();

    repo_denies(repo.path(), None).unwrap();

    assert_eq!(std::fs::read_to_string(&worktrees).unwrap(), "a file");
    assert_eq!(std::fs::read_link(&claude).unwrap(), target.path());
}

/// The sandbox holds a deny on an absent path with a mount point, so a directory
/// that cannot be created stops no session.
#[test]
fn a_denied_directory_that_cannot_be_created_is_still_denied() {
    use std::os::unix::fs::PermissionsExt;
    let (_tmp, repo) = repo_with_two_worktrees();
    let own = repo.join(".worktrees").join("s1");
    let read_only = |dir: &Path, on: bool| {
        let mode = if on { 0o555 } else { 0o755 };
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    for (parent, names, worktree) in [
        (repo.join(".git"), vec!["hooks"], Some(own.as_path())),
        (own.clone(), vec![".loom", ".claude"], Some(own.as_path())),
        (repo.clone(), vec![".claude"], None),
    ] {
        repo_denies(&repo, worktree).unwrap(); // Creates what still refuses a spawn.
        let dirs: Vec<PathBuf> = names.iter().map(|name| parent.join(name)).collect();
        for dir in &dirs {
            std::fs::remove_dir_all(dir).unwrap();
        }
        read_only(&parent, true);
        let denies = repo_denies(&repo, worktree);
        read_only(&parent, false);

        let denies = denies.unwrap();
        for dir in &dirs {
            assert!(!dir.exists(), "{}: is the test run as root?", dir.display());
            assert!(has(&denies.deny_write, dir.to_str().unwrap()), "{denies:?}");
        }
    }
}

#[test]
fn a_symlinked_modules_directory_refuses_the_spawn() {
    let (_tmp, repo) = repo_with_two_worktrees();
    let target = TempDir::new().unwrap();
    std::os::unix::fs::symlink(target.path(), repo.join(".git").join("modules")).unwrap();

    let error = repo_denies(&repo, None).unwrap_err();

    let message = format!("{error:#}");
    assert!(message.contains("modules is a symbolic link"), "{message}");
}

#[test]
fn a_worktree_session_keeps_its_own_submodule_directory_writable() {
    let (_tmp, repo) = repo_with_two_worktrees();
    let admin = repo.join(".git").join("worktrees").join("s1");
    let own = admin.join("modules");
    std::fs::create_dir(&own).unwrap();

    let denies = repo_denies(&repo, Some(&repo.join(".worktrees").join("s1"))).unwrap();

    for covering in [&admin, &own] {
        let path = covering.to_str().unwrap();
        assert!(!has(&denies.deny_write, path), "{denies:?}");
        assert!(
            !has(&denies.edit, &format!("Edit(/{path}/**)")),
            "{denies:?}"
        );
    }
}
