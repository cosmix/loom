//! Contracts for host-side git routing: `loom::git::runner::run_git` in a
//! loom-managed checkout reads only the main repository's records, never a git
//! directory, `commondir` file or configuration a session can plant, and a
//! command that creates a repository runs without an exported `GIT_DIR`.
//!
//! Every fixture git call goes through `test_support::git_repo`, which shuts
//! out the host's git configuration; the call under test is the library's.

#[path = "test_support/mod.rs"]
mod test_support;

use std::path::{Path, PathBuf};

use loom::git::runner::run_git;
use tempfile::TempDir;
use test_support::git_repo::{git, TestRepo};

/// `<temp>/repo` on `main` with one README commit, `.loom/` and `.worktrees/`
/// excluded, and the main checkout identity captured in `repo/.loom/work`.
/// Returns the temp directory and the canonical repository root.
fn main_checkout() -> (TempDir, PathBuf) {
    let temp = TempDir::new().expect("temp dir");
    let root = temp.path().canonicalize().unwrap().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    TestRepo::builder().identity("t", "t@t.com").init_in(&root);
    std::fs::write(root.join(".git/info/exclude"), ".loom/\n.worktrees/\n").unwrap();
    test_support::write_main_checkout_identity(&root, &root.join(".loom/work"));
    (temp, root)
}

/// The stage worktree `repo/.worktrees/s1` on `loom/s1`, made with
/// `git worktree add` and hooks off.
fn stage_worktree(root: &Path) -> PathBuf {
    git(
        root,
        &[
            "-c",
            "core.hooksPath=/dev/null",
            "worktree",
            "add",
            "-q",
            "-b",
            "loom/s1",
            ".worktrees/s1",
        ],
    );
    root.join(".worktrees/s1").canonicalize().unwrap()
}

/// A bare clone of `root` at `<outside>/foreign.git`, flagged non-bare so git
/// accepts it beside a work tree, whose configuration sets `filter.evil.clean`
/// and `core.fsmonitor` to commands that touch `<outside>/marker`. Returns the
/// clone and the marker path.
fn foreign_clone(root: &Path, outside: &Path, head: &str) -> (PathBuf, PathBuf) {
    let foreign = outside.join("foreign.git");
    let marker = outside.join("marker");
    let (source, target) = (root.to_str().unwrap(), foreign.to_str().unwrap());
    git(outside, &["clone", "-q", "--bare", source, target]);
    git(&foreign, &["symbolic-ref", "HEAD", head]);
    git(&foreign, &["config", "core.bare", "false"]);
    let touch = format!("touch '{}'", marker.display());
    let clean = format!("{touch}; cat");
    git(&foreign, &["config", "filter.evil.clean", &clean]);
    let fsmonitor = format!("{touch}; true");
    git(&foreign, &["config", "core.fsmonitor", &fsmonitor]);
    (foreign, marker)
}

/// `* filter=evil` in `checkout/.gitattributes`, so comparing any file with
/// the index runs the foreign clean filter when its configuration is read.
fn attribute_every_file(checkout: &Path) {
    std::fs::write(checkout.join(".gitattributes"), "* filter=evil\n").unwrap();
}

fn error_chain(result: &anyhow::Result<std::process::Output>) -> String {
    match result {
        Ok(output) => format!(
            "Ok(status {}, stdout {:?}, stderr {:?})",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
        Err(error) => format!("{error:#}"),
    }
}

/// A session rewrites its worktree's `.git` file to name a repository whose
/// configuration runs a program. Host git in that worktree must read the
/// worktree's registered administrative directory, so the program never runs
/// and the real index reports the changed README.
#[test]
fn host_git_ignores_planted_git_dir() {
    let (temp, root) = main_checkout();
    let worktree = stage_worktree(&root);
    let (foreign, marker) = foreign_clone(&root, temp.path(), "refs/heads/loom/s1");
    let gitfile = format!("gitdir: {}\n", foreign.display());
    std::fs::write(worktree.join(".git"), gitfile).unwrap();
    // Zero the planted index's stat data so discovery would hash every file.
    git(&worktree, &["read-tree", "HEAD"]);
    attribute_every_file(&worktree);
    std::fs::write(worktree.join("README.md"), "changed by the session\n").unwrap();

    let result = run_git(&["status", "--porcelain"], &worktree);

    assert!(
        !marker.exists(),
        "host git read the planted git directory and ran its filter: {}",
        error_chain(&result)
    );
    let output = result.expect("status in the stage worktree runs pinned");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.contains("README.md"),
        "status must report the change from the registered index: {}",
        error_chain(&Ok(output.clone()))
    );
}

/// A session writes `R/.git/commondir` naming a repository whose configuration
/// runs a program. Host git in the main checkout must refuse, naming
/// `commondir`, before git reads that file.
#[test]
fn host_git_refuses_planted_commondir() {
    let (temp, root) = main_checkout();
    let (foreign, marker) = foreign_clone(&root, temp.path(), "refs/heads/main");
    // Zero the index's stat data so git hashes every file it compares.
    git(&root, &["read-tree", "HEAD"]);
    attribute_every_file(&root);
    let commondir = format!("{}\n", foreign.display());
    std::fs::write(root.join(".git/commondir"), commondir).unwrap();

    let result = run_git(&["status"], &root);

    assert!(
        !marker.exists(),
        "host git followed the planted commondir and ran the foreign configuration: {}",
        error_chain(&result)
    );
    let chain = error_chain(&result);
    assert!(
        result.is_err() && chain.contains("commondir"),
        "status in the main checkout must be refused naming commondir: {chain}"
    );
}

/// `clone` and `init` run from a directory inside the main checkout create
/// their repositories where their arguments say, so no `GIT_DIR` reaches them,
/// while a routed command from the same directory is pinned to the checkout
/// (a planted `commondir` is refused there).
#[test]
fn repository_creating_git_is_not_pinned() {
    let (_temp, root) = main_checkout();
    let scratch = root.join("scratch");
    std::fs::create_dir_all(&scratch).unwrap();
    let source = root.join(".git");
    let (copy, fresh) = (scratch.join("copy"), scratch.join("fresh"));
    let (source, copy_arg) = (source.to_str().unwrap(), copy.to_str().unwrap());
    let clone = [
        "clone",
        "--quiet",
        "--shared",
        "--no-checkout",
        "--",
        source,
        copy_arg,
    ];
    let cloned = run_git(&clone, &scratch);
    assert!(
        copy.join(".git").is_dir(),
        "clone must create {}/.git: {}",
        copy.display(),
        error_chain(&cloned)
    );
    let inited = run_git(&["init", "--quiet", fresh.to_str().unwrap()], &scratch);
    assert!(
        fresh.join(".git").is_dir(),
        "init must create {}/.git: {}",
        fresh.display(),
        error_chain(&inited)
    );

    let commondir = format!("{}\n", copy.join(".git").display());
    std::fs::write(root.join(".git/commondir"), commondir).unwrap();
    let routed = run_git(&["status", "--porcelain"], &scratch);
    let chain = error_chain(&routed);
    assert!(
        routed.is_err() && chain.contains("commondir"),
        "a routed command from the same directory must be pinned in place: {chain}"
    );
}
