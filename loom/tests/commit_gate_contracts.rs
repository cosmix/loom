//! Contracts for the in-process `loom stage commit` path: a session without a
//! scratch directory is refused before any hook runs, and the operator path
//! needs a readable `user.token` read through the main state root.
//!
//! Each test drives the built binary in a stage worktree `R/.worktrees/s1` on
//! branch `loom/s1`, whose `.loom/work` is the link to the main state root
//! `R/.loom/work`, with one staged change.

#[path = "test_support/mod.rs"]
mod test_support;

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Output;
use tempfile::TempDir;

use test_support::git_repo::{git, isolate, TestRepo};

const STAGE: &str = "s1";
const BRANCH: &str = "refs/heads/loom/s1";

struct Fixture {
    _dir: TempDir,
    _home: TempDir,
    home: PathBuf,
    root: PathBuf,
    worktree: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().canonicalize().unwrap();
        TestRepo::builder()
            .identity("t", "t@t.com")
            .no_seed()
            .init_in(&root);
        std::fs::write(root.join(".git/info/exclude"), ".loom/\n.worktrees/\n").unwrap();
        std::fs::write(root.join("README.md"), "readme\n").unwrap();
        git(&root, &["add", "README.md"]);
        git(&root, &["commit", "-m", "readme"]);
        let work = root.join(".loom/work");
        test_support::write_main_checkout_identity(&root, &work);
        let worktree = root.join(".worktrees").join(STAGE);
        let wt = worktree.to_str().unwrap();
        git(&root, &["worktree", "add", "-b", "loom/s1", wt]);
        loom::git::ensure_work_symlink(&worktree, &root).unwrap();
        std::fs::write(worktree.join("change.txt"), "change\n").unwrap();
        git(&worktree, &["add", "change.txt"]);
        let home = TempDir::new().unwrap();
        Fixture {
            home: home.path().to_path_buf(),
            _home: home,
            _dir: dir,
            root,
            worktree,
        }
    }

    fn write_token(&self) {
        let path = self.root.join(".loom/work/user.token");
        std::fs::write(&path, "0123456789abcdef0123456789abcdef").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    }

    fn branch_tip(&self) -> String {
        git(&self.root, &["rev-parse", BRANCH])
    }

    /// `loom stage commit s1 -m "feat: x"` in the worktree with `env` added
    /// to an environment holding no inherited `LOOM_*` or `GIT_*` variable.
    fn commit(&self, env: &[(&str, &str)]) -> Output {
        let mut command = test_support::loom_command();
        isolate(&mut command);
        command
            .env("LOOM_HOME", &self.home)
            .current_dir(&self.worktree)
            .args(["stage", "commit", STAGE, "-m", "feat: x"]);
        for (key, value) in env {
            command.env(key, value);
        }
        command.output().expect("run loom stage commit")
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// The command failed, `stderr` names `needle`, and `loom/s1` is still at `before`.
fn assert_refused(fixture: &Fixture, output: &Output, before: &str, needle: &str) {
    let stdout = text(&output.stdout);
    let stderr = text(&output.stderr);
    assert!(
        !output.status.success(),
        "loom stage commit must be refused\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert!(
        stderr.contains(needle),
        "stderr must name {needle}\nstderr: {stderr}"
    );
    assert_eq!(fixture.branch_tip(), before, "loom/s1 must not move");
}

fn session_env(extra: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
    let mut env = vec![
        ("LOOM_SESSION_ID", "session-contract-1"),
        ("LOOM_STAGE_ID", STAGE),
    ];
    env.extend_from_slice(extra);
    env
}

#[test]
fn no_scratch_session_commit_is_refused() {
    let fixture = Fixture::new();
    fixture.write_token();
    let before = fixture.branch_tip();
    let output = fixture.commit(&session_env(&[]));
    assert_refused(&fixture, &output, &before, "LOOM_SCRATCH_DIR");
}

#[test]
fn operator_commit_needs_readable_token() {
    let fixture = Fixture::new();
    let before = fixture.branch_tip();
    let refused = fixture.commit(&[]);
    assert_refused(&fixture, &refused, &before, "user.token");

    fixture.write_token();
    let output = fixture.commit(&[]);
    let stdout = text(&output.stdout);
    assert!(
        output.status.success(),
        "the operator with a readable token must commit\nstdout: {stdout}\nstderr: {}",
        text(&output.stderr)
    );
    let after = fixture.branch_tip();
    assert!(
        stdout.contains(&format!("committed {after}")),
        "stdout must print the new commit: {stdout}"
    );
    let parent = git(&fixture.root, &["rev-parse", &format!("{after}^")]);
    assert_eq!(parent, before, "loom/s1 must move by exactly one commit");
}

#[test]
fn hook_context_session_needs_token() {
    let fixture = Fixture::new();
    let before = fixture.branch_tip();
    let output = fixture.commit(&session_env(&[("LOOM_HOOK_CONTEXT", "1")]));
    assert_refused(&fixture, &output, &before, "user.token");
}
