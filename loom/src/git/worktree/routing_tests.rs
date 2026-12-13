//! `host_route` classifies a directory by the filesystem alone, and the runner
//! defaults and pins keep session-written configuration from running programs.

use super::*;
use crate::git::runner::{run_git, run_git_pinned, CatFileBatch};
use crate::git::user_git::user_git;
use crate::git::worktree::WorktreeGit;
use crate::test_git::{git, git_unchecked, TestRepo};
use crate::verify::contracts::test_support::{contract_worktree, plant_foreign_git_dir};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;
use tempfile::TempDir;

const STAGE: &str = "s1";

/// `<tmp>/repo` with the captured identity and the stage worktree `.worktrees/s1`,
/// both canonical.
fn repository() -> (TempDir, PathBuf, PathBuf) {
    let tmp = TempDir::new().unwrap();
    let repo = tmp.path().canonicalize().unwrap().join("repo");
    let worktree = contract_worktree(&repo, STAGE);
    (tmp, repo, worktree)
}

fn main_route(repo: &Path) -> HostRoute {
    HostRoute::Main {
        repo_root: repo.to_path_buf(),
    }
}

fn stage_route(repo: &Path, top: &Path) -> HostRoute {
    HostRoute::Worktree {
        repo_root: repo.to_path_buf(),
        top: top.to_path_buf(),
    }
}

fn init(dir: &Path) {
    fs::create_dir_all(dir).unwrap();
    TestRepo::builder()
        .identity("t", "t@t.invalid")
        .init_in(dir);
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

#[test]
fn a_stage_worktree_routes_to_itself_from_its_root_and_below() {
    let (_tmp, repo, worktree) = repository();

    let expected = stage_route(&repo, &worktree);

    assert_eq!(host_route(&worktree).unwrap(), expected);
    assert_eq!(host_route(&worktree.join("src")).unwrap(), expected);
}

#[test]
fn a_worktree_that_lost_its_git_file_is_still_a_worktree() {
    let (_tmp, repo, worktree) = repository();
    fs::remove_file(worktree.join(".git")).unwrap();

    assert_eq!(
        host_route(&worktree).unwrap(),
        stage_route(&repo, &worktree)
    );
}

#[test]
fn the_operator_checkout_routes_to_itself_from_its_root_and_below() {
    let (_tmp, repo, _worktree) = repository();

    assert_eq!(host_route(&repo).unwrap(), main_route(&repo));
    assert_eq!(host_route(&repo.join("src")).unwrap(), main_route(&repo));
}

#[test]
fn a_repository_without_the_identity_is_unmanaged() {
    let (_tmp, repo, _worktree) = repository();
    let nested = repo.join("vendor/inner");
    init(&nested);
    let tmp = TempDir::new().unwrap();
    let uninitialized = tmp.path().join("plain-repo");
    init(&uninitialized);
    let bare_directory = tmp.path().join("no-repository");
    fs::create_dir_all(&bare_directory).unwrap();

    assert_eq!(host_route(&nested).unwrap(), HostRoute::Unmanaged);
    assert_eq!(host_route(&uninitialized).unwrap(), HostRoute::Unmanaged);
    assert_eq!(host_route(&bare_directory).unwrap(), HostRoute::Unmanaged);
}

#[test]
fn a_directory_that_cannot_be_classified_fails_every_command() {
    let tmp = TempDir::new().unwrap();
    let missing = tmp.path().join("missing");

    assert!(host_route(&missing).is_err());
    let error = WorktreeGit::discovered(&missing)
        .run(&["status"])
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("cannot resolve git working directory"),
        "{error:#}"
    );
}

#[test]
fn every_caller_directory_shape_reaches_its_registered_directory() {
    let (_tmp, repo, worktree) = repository();
    let nested = repo.join(".claude/.worktrees/x");
    fs::create_dir_all(&nested).unwrap();
    let registered = repo.join(".git/worktrees").join(STAGE);

    for dir in [worktree.clone(), worktree.join("src")] {
        assert_eq!(host_route(&dir).unwrap(), stage_route(&repo, &worktree));
        let pinned = WorktreeGit::discovered(&dir);
        assert_eq!(pinned.git_dir_path(), Some(registered.as_path()));
        let head = pinned.run_checked(&["symbolic-ref", "HEAD"]).unwrap();
        assert_eq!(head.trim(), "refs/heads/loom/s1");
    }
    for dir in [repo.clone(), repo.join("src"), nested] {
        assert_eq!(host_route(&dir).unwrap(), main_route(&repo));
        let git_dir = WorktreeGit::discovered(&dir)
            .run_checked(&["rev-parse", "--absolute-git-dir"])
            .unwrap();
        assert_eq!(Path::new(git_dir.trim()), repo.join(".git"));
    }
}

/// A main checkout whose `.gitattributes` gives every file the `x` diff driver,
/// with `README.md` modified. The configuration is written straight into the
/// repository, as a session with a detached single-file deny could.
fn configured_main(entries: &[(&str, &str)]) -> (TempDir, PathBuf, PathBuf) {
    let (tmp, repo, _worktree) = repository();
    let marker = repo.parent().unwrap().join("program-ran");
    let touch = format!("touch '{}'; true", marker.display());
    for (key, value) in entries {
        git(&repo, &["config", key, &value.replace("TOUCH", &touch)]);
    }
    fs::write(repo.join(".gitattributes"), "* diff=x\n").unwrap();
    fs::write(repo.join("README.md"), "changed\n").unwrap();
    (tmp, repo, marker)
}

/// The positive control shows the configuration does run `marker` under plain
/// git, then the runner's commands leave it absent.
fn assert_runner_ignores(repo: &Path, marker: &Path, control: &[&str], commands: &[&[&str]]) {
    git_unchecked(repo, control);
    assert!(marker.exists(), "control: plain git runs the program");
    fs::remove_file(marker).unwrap();
    for args in commands {
        let output = run_git(args, repo);
        assert!(!marker.exists(), "{args:?} ran it: {output:?}");
        output.unwrap();
    }
}

const DIFF_COMMANDS: [&[&str]; 3] = [&["diff"], &["log", "-p"], &["show", "HEAD"]];

#[test]
fn an_external_diff_program_never_runs() {
    let (_tmp, repo, marker) = configured_main(&[("diff.external", "TOUCH")]);

    assert_runner_ignores(&repo, &marker, &["diff"], &DIFF_COMMANDS);
}

#[test]
fn a_driver_diff_command_never_runs() {
    let (_tmp, repo, marker) = configured_main(&[("diff.x.command", "TOUCH")]);

    assert_runner_ignores(&repo, &marker, &["diff"], &DIFF_COMMANDS);
}

#[test]
fn a_text_converter_never_runs() {
    let (_tmp, repo, marker) = configured_main(&[("diff.x.textconv", "TOUCH")]);

    assert_runner_ignores(&repo, &marker, &["diff"], &DIFF_COMMANDS);
}

#[test]
fn a_configured_pager_is_replaced() {
    let (_tmp, repo, marker) = configured_main(&[("core.pager", "TOUCH")]);

    let pager = run_git(&["var", "GIT_PAGER"], &repo).unwrap();

    assert_eq!(stdout(&pager), "cat");
    assert!(!marker.exists());
}

#[test]
fn a_configured_credential_helper_never_runs() {
    let (tmp, repo, marker) = configured_main(&[("credential.helper", "!TOUCH")]);
    let request = tmp.path().join("request");
    fs::write(&request, "protocol=https\nhost=example.invalid\n\n").unwrap();
    let mut control = crate::test_git::git_command(&repo);
    control
        .args(["credential", "fill"])
        .env("GIT_TERMINAL_PROMPT", "0")
        .env_remove("GIT_ASKPASS")
        .env_remove("SSH_ASKPASS")
        .stdin(fs::File::open(&request).unwrap());
    control.output().unwrap();
    assert!(marker.exists(), "control: plain git runs the helper");
    fs::remove_file(&marker).unwrap();

    let file = fs::File::open(&request).unwrap();
    run_git_pinned(&["credential", "fill"], Some(file), &repo).unwrap();

    assert!(!marker.exists());
}

/// `protocol.ext.allow` in the repository outranks a command-line
/// `protocol.allow`, so both spellings of the permission are planted.
#[test]
fn an_ext_remote_is_refused_whatever_the_repository_allows() {
    for allow in [None, Some("protocol.ext.allow")] {
        let (_tmp, repo, marker) = configured_main(&[]);
        // `ext::` splits on spaces; `% ` keeps the command one argument.
        let url = format!("ext::sh -c touch% {}", marker.display());
        git(&repo, &["config", "remote.origin.url", &url]);
        if let Some(key) = allow {
            git(&repo, &["config", key, "always"]);
        }
        git_unchecked(
            &repo,
            &["-c", "protocol.ext.allow=always", "fetch", "origin"],
        );
        assert!(marker.exists(), "control: plain git runs the helper");
        fs::remove_file(&marker).unwrap();

        let output = run_git(&["fetch", "origin"], &repo).unwrap();

        assert!(!marker.exists(), "{allow:?}: {output:?}");
        assert!(!output.status.success(), "{output:?}");
    }
}

#[test]
fn a_planted_gitdir_pointer_is_never_followed() {
    let (_tmp, repo, worktree) = repository();
    let marker = plant_foreign_git_dir(&worktree);

    let status = run_git(&["status", "--porcelain"], &worktree).unwrap();
    let diff = WorktreeGit::discovered(&worktree).run(&["diff"]).unwrap();

    assert!(!marker.exists(), "{status:?} {diff:?}");
    assert!(stdout(&status).contains("README.md"), "{status:?}");
    assert!(stdout(&diff).contains("+changed"), "{diff:?}");
    let common = WorktreeGit::discovered(&worktree);
    assert_eq!(common.common_dir_path(), Some(repo.join(".git").as_path()));
}

// bespoke-git-fixture: the foreign repository is a bare clone made inside the test, so no shared
// helper has configured an identity for its `commit-tree`; the identity is passed with `-c` there.
/// A bare clone of `repo` one commit ahead on `main`, whose configuration runs
/// `marker` as a clean filter, named by `repo/.git/commondir`.
fn plant_commondir(repo: &Path) -> (PathBuf, PathBuf) {
    let outside = repo.parent().unwrap();
    let foreign = outside.join("foreign.git");
    let marker = outside.join("filter-ran");
    let (source, target) = (repo.to_str().unwrap(), foreign.to_str().unwrap());
    git(outside, &["clone", "-q", "--bare", source, target]);
    let tree = "main^{tree}";
    let ahead = git(
        &foreign,
        &[
            "-c",
            "user.name=f",
            "-c",
            "user.email=f@f.invalid",
            "commit-tree",
            "-p",
            "main",
            "-m",
            "foreign",
            tree,
        ],
    );
    git(&foreign, &["update-ref", "refs/heads/main", &ahead]);
    git(&foreign, &["config", "core.bare", "false"]);
    let filter = format!("touch '{}'; cat", marker.display());
    git(&foreign, &["config", "filter.evil.clean", &filter]);
    fs::write(repo.join(".git/commondir"), format!("{target}\n")).unwrap();
    (foreign, marker)
}

#[test]
fn a_planted_commondir_refuses_the_runner() {
    let (_tmp, repo, _worktree) = repository();
    let (_foreign, marker) = plant_commondir(&repo);

    let error = run_git(&["status"], &repo).unwrap_err();

    assert!(format!("{error:#}").contains("commondir"), "{error:#}");
    assert!(!marker.exists());
}

#[test]
fn a_planted_commondir_never_reaches_the_operators_git() {
    let (_tmp, repo, _worktree) = repository();
    let (_foreign, marker) = plant_commondir(&repo);

    let error = user_git(&repo).unwrap_err();

    assert!(format!("{error:#}").contains("commondir"), "{error:#}");
    assert!(!marker.exists());
}

#[test]
fn an_uninitialized_repository_is_still_discovered() {
    let tmp = TempDir::new().unwrap();
    let repo = tmp.path().join("repo");
    init(&repo);
    let marker = tmp.path().join("filter-ran");
    let filter = format!("touch '{}'; cat", marker.display());
    git(&repo, &["config", "filter.evil.clean", &filter]);
    fs::write(repo.join(".gitattributes"), "* filter=evil\n").unwrap();
    fs::write(repo.join("untracked"), "x\n").unwrap();

    let added = run_git(&["add", "untracked"], &repo).unwrap();

    assert!(added.status.success(), "{added:?}");
    assert!(marker.exists(), "control: its own configuration applies");
}

#[test]
fn a_clone_from_under_the_checkout_leaves_the_checkout_alone() {
    let (_tmp, repo, _worktree) = repository();
    let scratch = repo.join("scratch");
    fs::create_dir_all(&scratch).unwrap();
    let dest = scratch.join("copy");
    let config = fs::read(repo.join(".git/config")).unwrap();
    let head = git(&repo, &["rev-parse", "HEAD"]);
    let common = repo.join(".git");
    let args = [
        "clone",
        "--quiet",
        "--shared",
        "--no-checkout",
        "--",
        common.to_str().unwrap(),
        dest.to_str().unwrap(),
    ];

    let output = run_git(&args, &scratch).unwrap();

    assert!(output.status.success(), "{output:?}");
    assert!(dest.join(".git").is_dir());
    assert_eq!(fs::read(repo.join(".git/config")).unwrap(), config);
    assert_eq!(git(&repo, &["rev-parse", "HEAD"]), head);
}

#[test]
fn a_batch_reader_holds_its_private_directory_until_dropped() {
    let (_tmp, _repo, worktree) = repository();
    let mut batch = CatFileBatch::start(&worktree, 1024).unwrap();
    let object = batch.read("HEAD:README.md").unwrap();
    assert_eq!(
        object,
        crate::git::runner::BatchObject::Blob(b"base\n".to_vec())
    );
    drop(batch);

    let held = WorktreeGit::discovered(&worktree)
        .spawn_held(&["cat-file", "--batch"])
        .unwrap();
    let private = held
        .env
        .iter()
        .find(|(key, _)| key == "GIT_DIR")
        .map(|(_, value)| PathBuf::from(value))
        .unwrap();
    assert!(private.is_dir());
    drop(held);
    assert!(!private.exists());
}

/// The pin exports `GIT_WORK_TREE` to every command on the operator checkout;
/// `git worktree` must still act on the worktree its arguments name.
#[test]
fn worktree_commands_on_the_pinned_checkout_leave_it_alone() {
    let (_tmp, repo, _worktree) = repository();
    fs::write(repo.join("README.md"), "operator's edit\n").unwrap();

    for args in [
        &["worktree", "add", "-q", "-b", "loom/s2", ".worktrees/s2"][..],
        &["worktree", "repair"],
        &["worktree", "prune"],
    ] {
        let output = run_git(args, &repo).unwrap();
        assert!(output.status.success(), "{args:?}: {output:?}");
    }
    let added = repo.join(".worktrees/s2");
    assert_eq!(
        fs::read_to_string(added.join("README.md")).unwrap(),
        "base\n"
    );
    let removed = run_git(&["worktree", "remove", ".worktrees/s2"], &repo).unwrap();

    assert!(removed.status.success(), "{removed:?}");
    assert!(!added.exists());
    let readme = fs::read_to_string(repo.join("README.md")).unwrap();
    assert_eq!(readme, "operator's edit\n");
}

#[test]
fn a_git_entry_inside_a_stage_worktree_fails_closed() {
    let (_tmp, repo, worktree) = repository();
    let sub = worktree.join("sub");
    fs::create_dir_all(sub.join("deeper")).unwrap();
    fs::write(sub.join(".git"), "gitdir: /nonexistent\n").unwrap();

    for planted_identity in [false, true] {
        if planted_identity {
            let state = sub.join(".loom/work");
            fs::create_dir_all(&state).unwrap();
            fs::write(state.join("main-checkout-identity.json"), "{}").unwrap();
        }
        for dir in [sub.clone(), sub.join("deeper")] {
            let error = host_route(&dir).unwrap_err();
            let named = sub.join(".git").display().to_string();
            assert!(format!("{error:#}").contains(&named), "{error:#}");
            assert!(WorktreeGit::discovered(&dir).run(&["status"]).is_err());
        }
    }
    assert_eq!(
        host_route(&worktree).unwrap(),
        stage_route(&repo, &worktree)
    );
}

#[test]
fn the_outermost_stage_worktree_wins() {
    let (_tmp, repo, worktree) = repository();
    let inner = worktree.join("sub/.worktrees/x");
    let state = worktree.join("sub/.loom/work");
    fs::create_dir_all(&inner).unwrap();
    fs::create_dir_all(&state).unwrap();
    fs::write(state.join("main-checkout-identity.json"), "{}").unwrap();

    assert_eq!(host_route(&inner).unwrap(), stage_route(&repo, &worktree));
}
