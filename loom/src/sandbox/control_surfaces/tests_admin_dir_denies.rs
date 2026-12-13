//! The administrative directory denies of a session, by its relation to each
//! directory: its own keeps only `config.worktree` denied, every other one is
//! denied whole, nothing nests, and the common directory, `refs/` and the
//! object store stay writable.

use super::tests::{has, repo_with_two_worktrees};
use super::*;

/// The denies of a session at `worktree` (`None`: in the checkout) of `repo`.
fn denies_at(repo: &Path, worktree: Option<&Path>) -> Result<SessionDenies> {
    session_denies(&DenyInputs {
        repo_root: repo,
        state_root: &repo.join(".loom").join("work"),
        worktree,
        executable_dirs: &[],
        writable_roots: &[],
    })
}

/// The canonical git common directory of `repo`.
fn common(repo: &Path) -> PathBuf {
    repo.join(".git").canonicalize().unwrap()
}

/// Both session placements: in the stage worktree `s1`, and in the checkout.
fn placements(repo: &Path) -> [Option<PathBuf>; 2] {
    [Some(repo.join(".worktrees").join("s1")), None]
}

fn text(path: &Path) -> &str {
    path.to_str().unwrap()
}

/// `dir` is denied whole in both layers.
fn assert_denied_whole(denies: &SessionDenies, dir: &Path) {
    assert!(has(&denies.deny_write, text(dir)), "{dir:?}: {denies:?}");
    let rule = format!("Edit(/{}/**)", text(dir));
    assert!(has(&denies.edit, &rule), "{rule}: {denies:?}");
}

/// No entry of either layer lies strictly beneath `dir`.
fn assert_nothing_beneath(denies: &SessionDenies, dir: &Path) {
    for entry in &denies.deny_write {
        let beneath = Path::new(entry)
            .strip_prefix(dir)
            .is_ok_and(|rest| !rest.as_os_str().is_empty());
        assert!(!beneath, "{entry} lies beneath {dir:?}: {denies:?}");
    }
    let whole = format!("Edit(/{}/**)", text(dir));
    let prefix = format!("Edit(/{}/", text(dir));
    for rule in &denies.edit {
        let beneath = rule != &whole && rule.starts_with(&prefix);
        assert!(!beneath, "{rule} lies beneath {dir:?}: {denies:?}");
    }
}

#[test]
fn each_admin_dir_is_denied_by_its_relation_to_the_session() {
    let (_tmp, repo) = repo_with_two_worktrees();
    let registry = common(&repo).join("worktrees");
    let (s1, s2) = (registry.join("s1"), registry.join("s2"));

    let stage = denies_at(&repo, Some(&repo.join(".worktrees").join("s1"))).unwrap();
    let own_config = s1.join("config.worktree");
    assert!(has(&stage.deny_write, text(&own_config)), "{stage:?}");
    let rule = format!("Edit(/{})", text(&own_config));
    assert!(has(&stage.edit, &rule), "{stage:?}");
    assert!(!has(&stage.deny_write, text(&s1)), "{stage:?}");
    assert!(
        !has(&stage.edit, &format!("Edit(/{}/**)", text(&s1))),
        "{stage:?}"
    );
    assert!(
        !has(&stage.edit, &format!("Edit(/{})", text(&s1))),
        "{stage:?}"
    );
    assert_denied_whole(&stage, &s2);
    assert_nothing_beneath(&stage, &s2);

    let checkout = denies_at(&repo, None).unwrap();
    assert_denied_whole(&checkout, &s1);
    assert_denied_whole(&checkout, &s2);
    assert_nothing_beneath(&checkout, &s1);
    assert_nothing_beneath(&checkout, &s2);
}

#[test]
fn linked_operator_git_pointer_is_denied_without_blocking_main_git_directory() {
    let (_tmp, repo) = repo_with_two_worktrees();
    let linked = repo.join(".worktrees/s1");
    let pointer = linked.join(".git");
    let git_dir = common(&repo);
    let child = linked.join(".worktrees/child");
    let output = std::process::Command::new("git")
        .args(["worktree", "add", "-b", "loom/child"])
        .arg(&child)
        .current_dir(&linked)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    for worktree in [None, Some(child)] {
        let denies = denies_at(&linked, worktree.as_deref()).unwrap();
        assert!(has(&denies.deny_write, text(&pointer)));
        assert!(has(&denies.edit, &format!("Edit(/{})", text(&pointer))));
        assert!(has(&denies.edit, "Edit(.git)"));
        assert!(has(&denies.deny_write, text(&git_dir.join("config"))));
        assert!(has(&denies.deny_write, text(&git_dir.join("hooks"))));
        assert!(!has(&denies.deny_write, text(&git_dir)));
        assert!(!denies
            .deny_write
            .iter()
            .any(|path| Path::new(path).starts_with(&pointer) && Path::new(path) != pointer));
        let own = if worktree.is_some() {
            git_dir.join("worktrees/child")
        } else {
            git_dir.join("worktrees/s1")
        };
        assert!(!has(&denies.deny_write, text(&own)));
        assert!(!has(&denies.deny_write, text(&own.join("index"))));
        for name in ["config.worktree", "gitdir", "commondir"] {
            assert!(has(&denies.deny_write, text(&own.join(name))));
        }
    }
}

#[test]
fn anchored_linked_operator_keeps_pointer_and_admin_denies_if_pointer_is_removed() {
    let (_tmp, repo) = repo_with_two_worktrees();
    let linked = repo.join(".worktrees/s1");
    let state = linked.join(".loom/work");
    std::fs::create_dir_all(&state).unwrap();
    crate::git::worktree::capture_main_identity(&linked, &state).unwrap();
    std::fs::remove_file(linked.join(".git")).unwrap();
    let denies = denies_at(&linked, None).unwrap();
    assert!(has(&denies.deny_write, text(&linked.join(".git"))));
    let own = common(&repo).join("worktrees/s1");
    assert!(has(&denies.deny_write, text(&own.join("commondir"))));
    assert!(!has(&denies.deny_write, text(&own.join("index"))));
}

#[test]
fn no_admin_dir_deny_lies_beneath_another_deny() {
    let (_tmp, repo) = repo_with_two_worktrees();
    let registry = common(&repo).join("worktrees");
    for worktree in placements(&repo) {
        let denies = denies_at(&repo, worktree.as_deref()).unwrap();
        for outer in &denies.deny_write {
            for inner in &denies.deny_write {
                let (outer, inner) = (Path::new(outer), Path::new(inner));
                let nested = inner != outer && inner.starts_with(outer);
                let admin = outer.starts_with(&registry) || inner.starts_with(&registry);
                assert!(
                    !(nested && admin),
                    "{inner:?} lies beneath {outer:?} for {worktree:?}: {denies:?}"
                );
            }
        }
    }
}

#[test]
fn the_refs_the_objects_and_the_common_dir_stay_writable() {
    let (_tmp, repo) = repo_with_two_worktrees();
    let common = common(&repo);
    let kept = [common.clone(), common.join("refs"), common.join("objects")];
    for worktree in placements(&repo) {
        let denies = denies_at(&repo, worktree.as_deref()).unwrap();
        for entry in &denies.deny_write {
            let entry = Path::new(entry);
            for path in &kept {
                assert!(
                    !path.starts_with(entry),
                    "{entry:?} denies {path:?} for {worktree:?}: {denies:?}"
                );
            }
        }
    }
}

#[test]
fn an_unregistered_worktree_refuses_the_capsule_denies() {
    let (_tmp, repo) = repo_with_two_worktrees();
    let ghost = repo.join(".worktrees").join("ghost");
    std::fs::create_dir_all(&ghost).unwrap();

    let error = denies_at(&repo, Some(&ghost)).unwrap_err();

    assert!(format!("{error:#}").contains("ghost"), "{error:#}");
}

#[test]
fn a_stage_session_cannot_rewrite_its_own_worktree_git_pointer() {
    // A rewritten `.git` pointer names another git directory, whose
    // `core.fsmonitor` the next unsandboxed git in the worktree would run.
    let (_tmp, repo) = repo_with_two_worktrees();
    let worktree = repo.join(".worktrees").join("s1");
    let pointer = worktree.join(".git");

    let stage = denies_at(&repo, Some(&worktree)).unwrap();

    assert!(has(&stage.deny_write, text(&pointer)), "{stage:?}");
    let rule = format!("Edit(/{})", text(&pointer));
    assert!(has(&stage.edit, &rule), "{stage:?}");
    assert!(has(&stage.edit, "Edit(.git)"), "{stage:?}");
    assert!(!has(&stage.deny_write, text(&worktree)), "{stage:?}");

    let checkout = denies_at(&repo, None).unwrap();
    assert!(!has(&checkout.deny_write, text(&pointer)), "{checkout:?}");
}
