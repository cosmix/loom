//! Contract of `vouchable`: a changed file is vouched for only when a test
//! function reaches it and no source file holding inline tests the gate never
//! runs is involved.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use loom::context::worktree_graph::build_for_worktree;
use loom::verify::impact_tests::vouchable;
use tempfile::TempDir;

const FILES: &[(&str, &str)] = &[
    (
        "Cargo.toml",
        "[package]\nname = \"vouch_fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    ),
    ("build.rs", "fn main() {\n    let _ = 1;\n}\n"),
    (
        "src/lib.rs",
        "mod covered;\nmod inline;\nmod orphan;\nmod shadowed;\nmod caller;\n",
    ),
    (
        "src/covered.rs",
        "pub fn covered_unique_value() -> u32 {\n    1\n}\n\n\
         #[cfg(test)]\n#[path = \"covered_tests.rs\"]\nmod tests;\n",
    ),
    (
        "src/covered_tests.rs",
        "use super::*;\n\n#[test]\nfn covered_values_add_up() {\n    \
         let covered = covered_unique_value();\n    \
         let inline = inline_unique_value();\n    \
         let shadowed = shadowed_unique_value();\n    \
         assert_eq!(covered + inline + shadowed, 3);\n}\n",
    ),
    (
        "src/inline.rs",
        "pub fn inline_unique_value() -> u32 {\n    1\n}\n\n\
         #[test]\nfn inline_value_is_one() {\n    \
         let value = inline_unique_value();\n    assert_eq!(value, 1);\n}\n",
    ),
    (
        "src/orphan.rs",
        "pub fn orphan_unique_value() -> u32 {\n    7\n}\n",
    ),
    (
        "src/shadowed.rs",
        "pub fn shadowed_unique_value() -> u32 {\n    1\n}\n",
    ),
    (
        "src/caller.rs",
        "pub fn caller_unique_value() -> u32 {\n    \
         let value = shadowed_unique_value();\n    value + 1\n}\n\n\
         #[test]\nfn caller_value_is_two() {\n    \
         let value = caller_unique_value();\n    assert_eq!(value, 2);\n}\n",
    ),
    ("notes.md", "# Notes\n\nThe fixture crate for vouching.\n"),
];

fn git(root: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args([
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.com",
        ])
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .current_dir(root)
        .status()
        .expect("run git");
    assert!(status.success(), "git {args:?} failed");
}

/// A committed git repository holding the fixture crate.
fn fixture() -> TempDir {
    let temp = TempDir::new().expect("temp dir");
    let root = temp.path();
    git(root, &["init", "-q"]);
    for (path, content) in FILES {
        let path = root.join(path);
        fs::create_dir_all(path.parent().expect("a parent")).expect("create dir");
        fs::write(path, content).expect("write a fixture file");
    }
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "seed"]);
    temp
}

#[test]
fn vouchable_needs_a_test_that_reaches_the_file() {
    let temp = fixture();
    let root = temp.path().canonicalize().expect("canonical root");
    let graph = build_for_worktree(&root).expect("build the worktree graph");
    let changed: Vec<PathBuf> = FILES
        .iter()
        .map(|(path, _)| *path)
        .filter(|path| *path != "src/caller.rs")
        .chain(["src/gone.rs"])
        .map(PathBuf::from)
        .collect();

    let witnesses = vouchable(&graph, &root, &changed, &BTreeSet::new());

    for path in ["src/covered.rs", "src/covered_tests.rs"] {
        assert!(
            witnesses.contains_key(path),
            "{path} missing: {witnesses:?}"
        );
    }
    assert!(
        !witnesses["src/covered.rs"].is_empty(),
        "src/covered.rs has no witness"
    );
    let never = [
        "src/inline.rs",
        "src/orphan.rs",
        "src/shadowed.rs",
        "src/gone.rs",
        "src/lib.rs",
        "build.rs",
        "Cargo.toml",
        "notes.md",
    ];
    for path in never {
        assert!(
            !witnesses.contains_key(path),
            "{path} vouched: {witnesses:?}"
        );
    }
}
