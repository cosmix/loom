//! Tests for `changes`: listings relative to the working directory, the
//! sandbox artifacts left out, the special-file walk, and listed names that
//! cannot be shown as text.

use super::*;
use crate::git::runner::run_git;
use crate::test_git::git;
use crate::verify::contracts::test_support::{
    contract_worktree, contract_worktree_with, pinned, shell_contract_worktree, write_files,
};

fn set(paths: &[&str]) -> BTreeSet<String> {
    paths.iter().map(|path| path.to_string()).collect()
}

#[test]
fn paths_are_expressed_relative_to_the_working_directory() {
    let prefix = vec!["loom".to_string()];
    let paths = set(&[
        "loom/tests/a.rs",
        "doc/x.md",
        "loom",
        ".claude/settings.json",
    ]);
    assert_eq!(
        relative_to(&prefix, paths),
        vec!["../doc/x.md", "../loom", "tests/a.rs"]
    );
}

#[test]
fn at_the_worktree_root_paths_are_unchanged() {
    assert_eq!(
        relative_to(&[], set(&["src/lib.rs", ".loom/work/x"])),
        vec!["src/lib.rs"]
    );
}

#[test]
fn harness_files_stay_inside_the_working_directory() {
    let tmp = tempfile::TempDir::new().unwrap();
    let root = tmp.path();
    assert!(run_git(&["init", "-q"], root).unwrap().status.success());
    for file in ["loom/src/inside.rs", "other/outside.rs"] {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "").unwrap();
    }

    let repo = WorktreeGit::discovered(root);
    let files = harness_files(&repo, &root.join("loom"), &["**/*.rs".to_string()]).unwrap();

    assert_eq!(files, vec!["src/inside.rs"]);
}

#[test]
fn harness_files_ignore_the_operators_global_excludes() {
    for (worktree, extension) in [
        (contract_worktree as fn(&Path, &str) -> PathBuf, "rs"),
        (shell_contract_worktree, "py"),
    ] {
        let tmp = tempfile::TempDir::new().unwrap();
        let root = worktree(&tmp.path().join("repo"), "s1");
        let excludes = tmp.path().join("excludes");
        let included = format!("support/helper.{extension}");
        let ignored = format!("support/ignored.{extension}");
        std::fs::write(&excludes, format!("{included}\n")).unwrap();
        git(
            &root,
            &["config", "core.excludesFile", excludes.to_str().unwrap()],
        );
        write_files(&root, &[(".gitignore", &format!("{ignored}\n"))]);
        git(&root, &["add", ".gitignore"]);
        let commit = ["-c", "core.hooksPath=/dev/null", "commit", "-q", "-m", "x"];
        git(&root, &commit);
        write_files(&root, &[(&included, ""), (&ignored, "")]);

        let matches =
            harness_files(&pinned(&root), &root, &[format!("support/*.{extension}")]).unwrap();

        assert_eq!(matches, vec![included]);
    }
}

#[test]
fn harness_files_lists_a_file_hidden_by_the_repository_exclude_file() {
    let tmp = tempfile::TempDir::new().unwrap();
    let root = contract_worktree(&tmp.path().join("repo"), "s1");
    let exclude = git(&root, &["rev-parse", "--git-path", "info/exclude"]);
    let exclude = root.join(exclude);
    std::fs::create_dir_all(exclude.parent().unwrap()).unwrap();
    std::fs::write(exclude, "support/\n").unwrap();
    write_files(&root, &[("support/helper.rs", "")]);

    let matches = harness_files(&pinned(&root), &root, &["support/**".to_string()]).unwrap();

    assert_eq!(matches, vec!["support/helper.rs"]);
}

/// The sandbox's placeholders at protected dotfiles are not changes
/// the contract phase made; the same name tracked and modified, content
/// at a listed name, and a FIFO a session made are.
#[test]
fn untracked_sandbox_artifacts_are_not_changes() {
    let tmp = tempfile::TempDir::new().unwrap();
    let root = tmp.path();
    std::fs::write(root.join(".bashrc"), b"").unwrap();
    std::fs::write(root.join(".gitconfig"), b"").unwrap();
    std::fs::write(root.join(".mcp.json"), b"{}").unwrap();
    nix::unistd::mkfifo(&root.join("pipe"), nix::sys::stat::Mode::S_IRWXU).unwrap();
    let status = b"?? .bashrc\0?? .mcp.json\0?? pipe\0 M .gitconfig\0";

    let listed = status_paths(root, status).unwrap();

    assert_eq!(listed, vec![".mcp.json", "pipe", ".gitconfig"]);
}

/// A sandbox run from a subdirectory masks its protected names there: the
/// empty placeholder is no change, the same name holding content is.
#[test]
fn untracked_sandbox_artifacts_below_the_root_are_not_changes() {
    let tmp = tempfile::TempDir::new().unwrap();
    let worktree = contract_worktree(&tmp.path().join("repo"), "s1");
    std::fs::create_dir_all(worktree.join("src")).unwrap();
    std::fs::write(worktree.join("src/.mcp.json"), b"").unwrap();
    let repo = pinned(&worktree);
    let base = String::from_utf8(read_only(&repo, &["rev-parse", "HEAD"]).unwrap()).unwrap();
    let base = base.trim();

    assert!(!changed_paths(&repo, &worktree, base)
        .unwrap()
        .contains(&"src/.mcp.json".to_string()));

    std::fs::write(worktree.join("src/.mcp.json"), b"{}").unwrap();

    assert!(changed_paths(&repo, &worktree, base)
        .unwrap()
        .contains(&"src/.mcp.json".to_string()));
}

/// Git lists no FIFO, so the walk finds it; one inside an ignored
/// directory or `.git` is not looked for, and a symlink is not followed.
#[test]
fn special_files_are_found_outside_ignored_directories() {
    let tmp = tempfile::TempDir::new().unwrap();
    let worktree = contract_worktree(&tmp.path().join("repo"), "s1");
    for dir in ["loom/src", "target", "other/.git"] {
        std::fs::create_dir_all(worktree.join(dir)).unwrap();
    }
    std::fs::write(worktree.join(".gitignore"), "target/\n").unwrap();
    for fifo in [
        "loom/src/lib.rs",
        "other/pipe",
        "other/.git/pipe",
        "target/pipe",
    ] {
        nix::unistd::mkfifo(&worktree.join(fifo), nix::sys::stat::Mode::S_IRWXU).unwrap();
    }
    std::os::unix::fs::symlink("/dev", worktree.join("devices")).unwrap();

    let found = special_files(&pinned(&worktree), &worktree.join("loom")).unwrap();

    assert_eq!(found, vec!["src/lib.rs", "../other/pipe"]);
}

/// A symlink to a directory outside the worktree, where a session may
/// swap one in for a directory, is not listed: the FIFOs behind it are
/// not named.
#[test]
fn special_files_behind_a_symlinked_directory_are_not_named() {
    let tmp = tempfile::TempDir::new().unwrap();
    let worktree = contract_worktree(&tmp.path().join("repo"), "s1");
    let outside = tmp.path().join("outside");
    std::fs::create_dir_all(outside.join("nested")).unwrap();
    for fifo in ["pipe", "nested/pipe"] {
        nix::unistd::mkfifo(&outside.join(fifo), nix::sys::stat::Mode::S_IRWXU).unwrap();
    }
    std::os::unix::fs::symlink(&outside, worktree.join("swapped")).unwrap();

    assert!(special_files(&pinned(&worktree), &worktree)
        .unwrap()
        .is_empty());
}

/// Names that are not UTF-8 are reported with byte escapes, not mangled.
#[cfg(target_os = "linux")]
#[test]
fn special_files_with_non_utf8_names_are_named_losslessly() {
    let tmp = tempfile::TempDir::new().unwrap();
    let worktree = contract_worktree(&tmp.path().join("repo"), "s1");
    let dir = worktree.join("loom").join(OsStr::from_bytes(b"d\xfe"));
    std::fs::create_dir_all(&dir).unwrap();
    let fifo = dir.join(OsStr::from_bytes(b"p\xff"));
    nix::unistd::mkfifo(&fifo, nix::sys::stat::Mode::S_IRWXU).unwrap();

    let found = special_files(&pinned(&worktree), &worktree.join("loom")).unwrap();

    assert_eq!(found, vec!["d\\xfe/p\\xff"]);
}

/// The file name a writer can give to forge a line of a refusal message.
const FORGED_NAME: &str = "a\nFORGED: contract 0 cannot pass";

/// A changed name holding a newline is refused, shown escaped on one line:
/// as text it would name another file, and raw it would break the message.
#[test]
fn a_changed_name_with_a_newline_is_refused_escaped() {
    let tmp = tempfile::TempDir::new().unwrap();
    let worktree = contract_worktree(&tmp.path().join("repo"), "s1");
    std::fs::create_dir_all(worktree.join("tests/fixtures")).unwrap();
    std::fs::write(worktree.join("tests/fixtures").join(FORGED_NAME), "").unwrap();
    let repo = pinned(&worktree);
    let head = read_only(&repo, &["rev-parse", "HEAD"]).unwrap();
    let base = String::from_utf8(head).unwrap();

    let error = changed_paths(&repo, &worktree, base.trim()).unwrap_err();

    let message = format!("{error:#}");
    assert!(!message.contains('\n'), "{message}");
    assert!(
        message.contains("tests/fixtures/a\\nFORGED: contract 0 cannot pass"),
        "{message}"
    );
}

/// A harness match whose name holds a newline is refused; such a name the
/// globs do not match is no harness file and is left out.
#[test]
fn a_harness_match_with_a_newline_is_refused() {
    let tmp = tempfile::TempDir::new().unwrap();
    let worktree = contract_worktree(&tmp.path().join("repo"), "s1");
    std::fs::create_dir_all(worktree.join("tests/fixtures")).unwrap();
    std::fs::write(worktree.join("tests/fixtures").join(FORGED_NAME), "").unwrap();
    std::fs::write(worktree.join("tests/fixtures/plain.txt"), "").unwrap();
    let repo = pinned(&worktree);

    let error = harness_files(&repo, &worktree, &["tests/fixtures/**".to_string()]).unwrap_err();
    assert!(!format!("{error:#}").contains('\n'), "{error:#}");

    let others = harness_files(&repo, &worktree, &["tests/fixtures/*.txt".to_string()]).unwrap();
    assert_eq!(others, vec!["tests/fixtures/plain.txt"]);
}

/// The base's harness files are named as the worktree's are, whatever the
/// worktree still holds.
#[test]
fn the_bases_harness_files_are_relative_to_the_working_dir() {
    let tmp = tempfile::TempDir::new().unwrap();
    let base = [
        ("services/api/tests/data/a.txt", "a"),
        ("services/api/tests/other.txt", "b"),
        ("tests/data/a.txt", "another package's"),
    ];
    let worktree = contract_worktree_with(&tmp.path().join("repo"), "s1", &base);
    let working_dir = worktree.join("services/api");
    std::fs::remove_file(working_dir.join("tests/data/a.txt")).unwrap();
    std::fs::write(working_dir.join("tests/data/new.txt"), "new").unwrap();
    let harness = ["tests/data/**".to_string()];
    let repo = pinned(&worktree);
    let found = harness_files_at(&repo, &working_dir, "HEAD", &harness).unwrap();
    assert_eq!(found, BTreeSet::from(["tests/data/a.txt".to_string()]));
    let at_top = harness_files_at(&repo, &worktree, "HEAD", &harness).unwrap();
    assert_eq!(at_top, BTreeSet::from(["tests/data/a.txt".to_string()]));
}

#[test]
fn harness_files_read_a_bracketed_directory_name_literally() {
    let tmp = tempfile::TempDir::new().unwrap();
    let root = contract_worktree(&tmp.path().join("repo"), "s1");
    write_files(
        &root,
        &[("app/[id]/fixtures/a.json", ""), ("app/id/a.json", "")],
    );
    let harness = ["app/[id]/**".to_string()];

    let matches = harness_files(&pinned(&root), &root, &harness).unwrap();

    assert_eq!(matches, vec!["app/[id]/fixtures/a.json"]);
}
