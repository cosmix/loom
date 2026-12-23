//! Tests of `GitTree` against temporary repositories.

use std::fs;
use std::path::Path;

use tempfile::TempDir;

use crate::test_git::{git, TestRepo};

use super::{GitTree, TreeView};

fn write_file(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent dirs");
    }
    fs::write(path, content).expect("write fixture file");
}

fn repo() -> TempDir {
    let temp = TempDir::new().expect("create temp dir");
    let root = temp.path();
    TestRepo::builder().no_seed().init_in(root);
    write_file(
        root,
        "src/store/load.py",
        "def load_store(path):\n    return path\n",
    );
    write_file(
        root,
        "internal/store/load.go",
        "package store\n\nfunc LoadStore() {}\n",
    );
    write_file(root, "src/lib.rs", "pub fn load_store() {}\n");
    write_file(root, "notes/odd.txt", "-v\na.b*\n");
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "initial"]);
    temp
}

#[test]
fn tracked_files_lists_head_only() {
    let repo = repo();
    let root = repo.path();
    write_file(root, "src/extra.py", "def extra():\n    pass\n");
    write_file(root, "src/staged.py", "def staged():\n    pass\n");
    git(root, &["add", "src/staged.py"]);

    let tree = GitTree::at_head(root).expect("construct GitTree");
    let files = tree.tracked_files().expect("list tracked files");
    assert_eq!(
        files,
        vec![
            "internal/store/load.go",
            "notes/odd.txt",
            "src/lib.rs",
            "src/store/load.py",
        ]
    );
}

#[test]
fn a_word_in_the_working_tree_only_is_not_held() {
    let repo = repo();
    let root = repo.path();
    write_file(
        root,
        "src/store/load.py",
        "def brand_new_symbol():\n    pass\n",
    );

    let tree = GitTree::at_head(root).expect("construct GitTree");
    assert!(tree
        .files_holding_word("brand_new_symbol")
        .expect("search working-tree-only word")
        .is_empty());
    assert_eq!(
        tree.files_holding_word("load_store")
            .expect("search HEAD word"),
        vec!["src/lib.rs", "src/store/load.py"]
    );
}

#[test]
fn a_word_matches_whole_words_in_every_language() {
    let repo = repo();
    let tree = GitTree::at_head(repo.path()).expect("construct GitTree");
    assert_eq!(
        tree.files_holding_word("LoadStore")
            .expect("search Go symbol"),
        vec!["internal/store/load.go"]
    );
    assert!(tree
        .files_holding_word("load")
        .expect("search partial word")
        .is_empty());
}

#[test]
fn a_dash_word_and_regex_chars_are_literal() {
    let repo = repo();
    let root = repo.path();
    write_file(root, "notes/other.txt", "axb\n");
    git(root, &["add", "notes/other.txt"]);
    git(root, &["commit", "-q", "-m", "add other"]);

    let tree = GitTree::at_head(root).expect("construct GitTree");
    assert_eq!(
        tree.files_holding_word("-v").expect("search dash word"),
        vec!["notes/odd.txt"]
    );
    assert_eq!(
        tree.files_holding_word("a.b*")
            .expect("search regex-metachar word"),
        vec!["notes/odd.txt"]
    );
}

#[test]
fn an_unsafe_word_is_refused_before_git_runs() {
    let temp = TempDir::new().expect("create temp dir");
    let tree = GitTree::at_head(temp.path()).expect("construct GitTree");

    assert!(tree.files_holding_word("").is_err());
    let space_err = tree
        .files_holding_word("two words")
        .expect_err("whitespace must fail")
        .to_string();
    assert!(
        space_err.contains("whitespace or a control character"),
        "{space_err}"
    );
    assert!(tree.files_holding_word("line\nbreak").is_err());
}

#[test]
fn exists_answers_files_and_directories() {
    let repo = repo();
    let root = repo.path();
    write_file(root, "src/extra.py", "x = 1\n");

    let tree = GitTree::at_head(root).expect("construct GitTree");
    assert!(tree.exists("src/store/load.py").expect("tracked file"));
    assert!(tree.exists("src/store").expect("tracked dir"));
    assert!(tree.exists("src/store/").expect("tracked dir with slash"));
    assert!(tree.exists("internal").expect("nested tracked dir"));
    assert!(!tree.exists("src/stor").expect("prefix of dir name"));
    assert!(!tree.exists("src/store/load").expect("prefix of file name"));
    assert!(!tree.exists("").expect("empty path"));
    assert!(!tree.exists("src/extra.py").expect("uncommitted file"));
}

#[test]
fn a_directory_that_is_not_a_repository_is_an_error() {
    let temp = TempDir::new().expect("create temp dir");
    let tree = GitTree::at_head(temp.path()).expect("construct GitTree");
    assert!(tree.tracked_files().is_err());
}

#[test]
fn a_submodule_recurse_setting_lists_no_submodule_files() {
    let module = repo();
    let repo = repo();
    let root = repo.path();
    let source = module.path().to_str().expect("utf-8 temp path");
    let allow = "protocol.file.allow=always";
    git(
        root,
        &["-c", allow, "submodule", "add", "-q", source, "vendor"],
    );
    git(root, &["commit", "-q", "-m", "add submodule"]);
    git(root, &["config", "submodule.recurse", "true"]);

    let tree = GitTree::at_head(root).expect("construct GitTree");
    assert_eq!(
        tree.files_holding_word("load_store").expect("search"),
        vec!["src/lib.rs", "src/store/load.py"]
    );
}

#[test]
fn a_word_is_searched_once_per_tree() {
    let repo = repo();
    let root = repo.path();
    let tree = GitTree::at_head(root).expect("construct GitTree");
    let first = tree.files_holding_word("load_store").expect("first search");
    write_file(root, "src/more.py", "load_store\n");
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "more"]);
    assert_eq!(tree.files_holding_word("load_store").expect("again"), first);
}
