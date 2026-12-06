//! Contract tests for `loom docs show` and `loom docs move`: every refusal
//! leaves the tree untouched, a move rewrites `.gitignore`, stages its rename
//! and never commits.

#[path = "test_support/mod.rs"]
mod test_support;

use std::path::Path;
use std::process::{Command, Output};

use tempfile::TempDir;
use test_support::git_repo::{isolate, TestRepo};

const INDEX: &str = "doc/loom/knowledge/INDEX.md";

/// A repository holding a committed `doc/loom/knowledge/INDEX.md`, plus the
/// TempDir that serves as its user tier.
fn repo_with_tree() -> (TestRepo, TempDir) {
    let repo = TestRepo::builder().no_seed().create();
    repo.commit_file(INDEX, "# Knowledge Index\n", "add knowledge tree");
    (repo, TempDir::new().expect("loom home"))
}

fn loom(repo: &Path, home: &Path, args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_loom"));
    isolate(&mut command);
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("LOOM_") {
            command.env_remove(key);
        }
    }
    command
        .env("LOOM_HOME", home)
        .current_dir(repo)
        .args(args)
        .output()
        .expect("run loom")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn assert_refused(output: &Output, needles: &[&str]) {
    let err = stderr(output);
    assert!(!output.status.success(), "the move must be refused:\n{err}");
    for needle in needles {
        assert!(
            err.contains(needle),
            "stderr must contain {needle:?}:\n{err}"
        );
    }
}

fn commit_count(repo: &TestRepo) -> String {
    repo.git(&["rev-list", "--count", "HEAD"])
}

fn has_line(text: &str, line: &str) -> bool {
    text.lines().any(|candidate| candidate.trim() == line)
}

#[test]
fn move_refuses_with_worktrees() {
    let (repo, home) = repo_with_tree();
    std::fs::create_dir_all(repo.path().join(".worktrees/s1")).expect("stage worktree dir");

    let output = loom(repo.path(), home.path(), &["docs", "move", "docs"]);

    assert_refused(&output, &["worktree"]);
    assert!(repo.path().join(INDEX).is_file(), "doc/ must stay in place");
    assert!(!repo.path().join("docs").exists(), "docs/ must not appear");
}

#[test]
fn move_refuses_dirty_root() {
    let (repo, home) = repo_with_tree();
    let index = repo.path().join(INDEX);
    std::fs::write(&index, "# Knowledge Index\n\nuncommitted edit\n").expect("edit index");

    let output = loom(repo.path(), home.path(), &["docs", "move", "docs"]);

    assert_refused(&output, &["uncommitted"]);
    let kept = std::fs::read_to_string(&index).expect("index still in doc/");
    assert!(kept.contains("uncommitted edit"), "the edit must stay put");
    assert!(!repo.path().join("docs").exists(), "docs/ must not appear");
}

#[test]
fn move_rewrites_gitignore() {
    let (repo, home) = repo_with_tree();
    let before = "doc/plans/DONE-*\n/doc/loom/summaries/\n!doc/plans/keep.md\n/doc/tmp\ntarget/\n";
    repo.commit_file(".gitignore", before, "add gitignore");
    let commits = commit_count(&repo);

    let output = loom(repo.path(), home.path(), &["docs", "move", "docs"]);

    assert!(output.status.success(), "move failed:\n{}", stderr(&output));
    assert!(repo.path().join("docs/loom/knowledge/INDEX.md").is_file());
    assert!(!repo.path().join("doc").exists(), "doc/ must be gone");
    let ignore = std::fs::read_to_string(repo.path().join(".gitignore")).expect("gitignore");
    for line in [
        "docs/plans/DONE-*",
        "/docs/loom/summaries/",
        "!docs/plans/keep.md",
        "/docs/tmp",
        "target/",
    ] {
        assert!(has_line(&ignore, line), "missing {line:?} in:\n{ignore}");
    }
    assert_eq!(ignore.lines().count(), 5, "no extra lines:\n{ignore}");
    assert_eq!(commit_count(&repo), commits, "the move must not commit");
}

#[test]
fn move_refuses_colliding_target() {
    let (repo, home) = repo_with_tree();
    repo.commit_file("doc/plans/PLAN-a.md", "# Plan A\n", "add plan");
    repo.commit_file("docs/plans/guide.md", "# Guide\n", "add guide");

    let output = loom(repo.path(), home.path(), &["docs", "move", "docs"]);

    assert_refused(&output, &["already exists in", "plans"]);
    assert!(repo.path().join(INDEX).is_file(), "doc/ must stay whole");
    assert!(
        !repo.path().join("docs/loom").exists(),
        "nothing half-moved"
    );
    assert!(repo.path().join("doc/plans/PLAN-a.md").is_file());
}

#[test]
fn move_stages_without_gitignore() {
    let (repo, home) = repo_with_tree();
    let commits = commit_count(&repo);

    let output = loom(repo.path(), home.path(), &["docs", "move", "docs"]);

    assert!(output.status.success(), "move failed:\n{}", stderr(&output));
    let staged = repo.git(&["diff", "--cached", "--name-status"]);
    assert!(
        staged
            .lines()
            .any(|line| line.starts_with('R') && line.ends_with("docs/loom/knowledge/INDEX.md")),
        "the rename must be staged:\n{staged}"
    );
    assert_eq!(commit_count(&repo), commits, "the move must not commit");
}

#[test]
fn docs_cli_end_to_end() {
    let (repo, home) = repo_with_tree();

    let shown = stdout(&loom(repo.path(), home.path(), &["docs", "show"]));
    assert!(has_line(&shown, "root: doc"), "show:\n{shown}");
    assert!(has_line(&shown, "source: tree"), "show:\n{shown}");

    let moved = loom(repo.path(), home.path(), &["docs", "move", "docs"]);
    assert!(moved.status.success(), "move failed:\n{}", stderr(&moved));
    assert!(stdout(&moved).contains("loom knowledge sync"), "next steps");

    let shown = stdout(&loom(repo.path(), home.path(), &["docs", "show"]));
    assert!(has_line(&shown, "root: docs"), "show:\n{shown}");

    // Commit the staged move so the repeat is refused for the target alone.
    repo.git(&["commit", "-q", "-m", "move docs root"]);
    let again = loom(repo.path(), home.path(), &["docs", "move", "docs"]);
    assert_refused(&again, &["already"]);
}
