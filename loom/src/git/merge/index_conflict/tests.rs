use std::io::{Seek, Write};
use std::path::Path;
use std::process::Stdio;

use tempfile::TempDir;

use super::*;
use crate::git::merge::test_support::{
    commit_file, git_ok, git_out, init_repo, isolated_git, lock_dir, rev, snapshot, stage_branch,
};
use crate::git::merge::{merge_stage, merge_tree, MergeGate, MergeResult};
use crate::test_git::git_command;

const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

fn knowledge(docs: &str) -> String {
    format!("{docs}/loom/knowledge")
}

fn index_path(docs: &str) -> String {
    format!("{docs}/loom/knowledge/INDEX.md")
}

/// Commit the index regenerated over the checkout's `<docs>/loom/knowledge`.
fn commit_index(root: &Path, docs: &str) {
    let text = generate_index(&root.join(knowledge(docs))).expect("generate the index");
    commit_file(root, &index_path(docs), &text, "regenerate index");
}

/// `main` and `loom/s1` each add one topic under `<docs>/loom/knowledge` and
/// regenerate the index, so their merge conflicts in `INDEX.md` alone.
/// `attributes`, when given, is committed as `.gitattributes` first.
fn index_conflict_repo(docs: &str, attributes: Option<&str>) -> TempDir {
    let repo = init_repo();
    let root = repo.path();
    if let Some(attributes) = attributes {
        commit_file(root, ".gitattributes", attributes, "attributes");
    }
    diverge_indexes(root, docs);
    repo
}

/// The two diverging knowledge commits of [`index_conflict_repo`], on top of
/// what `root` already holds.
fn diverge_indexes(root: &Path, docs: &str) {
    let dir = knowledge(docs);
    let tier1 = format!("{dir}/architecture.md");
    commit_file(root, &tier1, "# Architecture\n\n> Tier one.\n", "tier 1");
    commit_index(root, docs);
    git_ok(root, &["checkout", "-q", "-b", "loom/s1", "main"]);
    let alpha = "# Alpha\n\n> Alpha topic $Id$ marker.\n\nBody.\n";
    commit_file(root, &format!("{dir}/patterns/alpha.md"), alpha, "alpha");
    commit_index(root, docs);
    git_ok(root, &["checkout", "-q", "main"]);
    let beta = "# Beta\n\n> Beta topic.\n";
    commit_file(root, &format!("{dir}/patterns/beta.md"), beta, "beta");
    commit_index(root, docs);
}

/// `generate_index` over the knowledge files of `tree`, written from raw blobs.
fn expected_index(root: &Path, tree: &str, docs: &str) -> String {
    let dir = knowledge(docs);
    let files = TempDir::new().unwrap();
    let listing = git_out(root, &["ls-tree", "-r", "--name-only", tree, "--", &dir]);
    for path in listing.lines().filter(|path| !path.ends_with("/INDEX.md")) {
        let relative = path.strip_prefix(&format!("{dir}/")).unwrap();
        let blob = isolated_git(root, &["cat-file", "blob", &format!("{tree}:{path}")]);
        assert!(blob.status.success(), "{blob:?}");
        let target = files.path().join(relative);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(target, blob.stdout).unwrap();
    }
    generate_index(files.path()).unwrap()
}

/// The `INDEX.md` text `tree` holds for `docs`.
fn index_in(root: &Path, tree: &str, docs: &str) -> String {
    let blob = isolated_git(root, &["show", &format!("{tree}:{}", index_path(docs))]);
    assert!(blob.status.success(), "{blob:?}");
    String::from_utf8(blob.stdout).unwrap()
}

fn resolved_tree(root: &Path) -> String {
    match merge_tree_resolving_index(root, "main", "loom/s1").unwrap() {
        TreeMerge::Clean { tree } => tree,
        conflict => panic!("expected the index conflict resolved, got {conflict:?}"),
    }
}

/// The fixture conflicts as `merge_tree` reports it, and
/// `merge_tree_resolving_index` returns that same conflict.
fn assert_conflict_unchanged(root: &Path, label: &str) {
    let expected = merge_tree(root, "main", "loom/s1").unwrap();
    assert!(
        matches!(expected, TreeMerge::Conflict { .. }),
        "{label}: fixture must conflict, got {expected:?}"
    );
    let merged = merge_tree_resolving_index(root, "main", "loom/s1").unwrap();
    assert_eq!(merged, expected, "{label}");
}

#[test]
fn the_resolved_tree_differs_from_the_conflict_tree_only_in_the_index() {
    let repo = index_conflict_repo("doc", None);
    let root = repo.path();
    let TreeMerge::Conflict {
        tree: conflicted, ..
    } = merge_tree(root, "main", "loom/s1").unwrap()
    else {
        panic!("the fixture must conflict");
    };
    let tree = resolved_tree(root);
    let changed = git_out(
        root,
        &["diff-tree", "-r", "--name-only", &conflicted, &tree],
    );
    assert_eq!(changed, index_path("doc"));
    assert_eq!(
        index_in(root, &tree, "doc"),
        expected_index(root, &tree, "doc")
    );
}

#[test]
fn an_index_replaced_by_symlinks_stays_a_conflict() {
    let repo = index_conflict_repo("doc", None);
    let root = repo.path();
    let index = index_path("doc");
    for (branch, link) in [("loom/s1", "architecture.md"), ("main", "patterns/beta.md")] {
        git_ok(root, &["checkout", "-q", branch]);
        std::fs::remove_file(root.join(&index)).unwrap();
        std::os::unix::fs::symlink(link, root.join(&index)).unwrap();
        git_ok(root, &["add", "--", &index]);
        git_ok(root, &["commit", "-q", "-m", "link index"]);
    }
    let mode = git_out(root, &["ls-tree", "loom/s1", "--", &index]);
    assert!(mode.starts_with("120000"), "fixture precondition: {mode}");
    assert_conflict_unchanged(root, "symlinked index");
}

#[test]
fn a_topic_over_the_read_bound_leaves_the_conflict() {
    let repo = index_conflict_repo("doc", None);
    let root = repo.path();
    git_ok(root, &["checkout", "-q", "loom/s1"]);
    let big = "x".repeat(MAX_KNOWLEDGE_FILE_BYTES + 1);
    commit_file(
        root,
        "doc/loom/knowledge/patterns/big.md",
        &big,
        "big topic",
    );
    git_ok(root, &["checkout", "-q", "main"]);
    assert_conflict_unchanged(root, "oversized topic");
}

#[test]
fn a_repository_root_index_conflict_stays_a_conflict() {
    let repo = index_conflict_repo("doc", None);
    let root = repo.path();
    commit_file(root, "INDEX.md", "base\n", "root index");
    stage_branch(root, "s2", &[("INDEX.md", "branch\n")]);
    commit_file(root, "INDEX.md", "main\n", "main root index");
    let merged = merge_tree_resolving_index(root, "main", "loom/s2").unwrap();
    assert_eq!(merged, merge_tree(root, "main", "loom/s2").unwrap());
    let TreeMerge::Conflict { paths, .. } = merged else {
        panic!("a root INDEX.md conflict must stay a conflict");
    };
    assert_eq!(paths, ["INDEX.md"]);
}

#[test]
fn a_non_default_docs_root_resolves_its_own_index() {
    let repo = index_conflict_repo("docs", None);
    let root = repo.path();
    let tree = resolved_tree(root);
    let index = index_in(root, &tree, "docs");
    assert_eq!(index, expected_index(root, &tree, "docs"));
    assert!(index.contains("alpha") && index.contains("beta"), "{index}");
}

#[test]
fn the_operator_checkout_does_not_change_the_resolution() {
    let repo = index_conflict_repo("doc", None);
    let root = repo.path();
    let expected = resolved_tree(root);

    git_ok(root, &["checkout", "-q", "--orphan", "unrelated"]);
    git_ok(root, &["rm", "-rq", "--cached", "."]);
    git_ok(root, &["commit", "-q", "--allow-empty", "-m", "unrelated"]);
    let unrelated = rev(root, "HEAD");
    git_ok(root, &["checkout", "-q", "--detach", &unrelated]);
    let stray = root.join("docs/loom/knowledge/architecture.md");
    std::fs::create_dir_all(stray.parent().unwrap()).unwrap();
    std::fs::write(&stray, "# Stray root\n").unwrap();
    let before = snapshot(root);

    assert_eq!(resolved_tree(root), expected);
    assert!(snapshot(root) == before, "the checkout changed");
}

#[test]
fn a_knowledge_root_moved_on_one_side_stays_a_conflict() {
    let repo = init_repo();
    let root = repo.path();
    let tier1 = "doc/loom/knowledge/architecture.md";
    commit_file(root, tier1, "# Architecture\n\n> Tier one.\n", "tier 1");
    commit_index(root, "doc");
    git_ok(root, &["checkout", "-q", "-b", "loom/s1", "main"]);
    git_ok(root, &["mv", "doc", "docs"]);
    git_ok(root, &["commit", "-q", "-m", "move the docs root"]);
    commit_file(
        root,
        "docs/loom/knowledge/patterns/alpha.md",
        "# Alpha\n",
        "alpha",
    );
    commit_index(root, "docs");
    git_ok(root, &["checkout", "-q", "main"]);
    commit_file(
        root,
        "doc/loom/knowledge/patterns/beta.md",
        "# Beta\n",
        "beta",
    );
    commit_index(root, "doc");

    let TreeMerge::Conflict { paths, .. } = merge_tree(root, "main", "loom/s1").unwrap() else {
        panic!("the fixture must conflict");
    };
    assert!(
        paths
            .iter()
            .any(|path| path.ends_with("loom/knowledge/INDEX.md")),
        "fixture precondition: {paths:?}"
    );
    assert_conflict_unchanged(root, "moved docs root");
}

#[test]
fn ident_attributes_never_expand_the_regenerated_index() {
    let repo = index_conflict_repo("doc", Some("*.md ident\n"));
    let root = repo.path();
    let tree = resolved_tree(root);
    let index = index_in(root, &tree, "doc");
    assert_eq!(index, expected_index(root, &tree, "doc"));
    assert!(index.contains("$Id$") && !index.contains("$Id:"), "{index}");
}

#[test]
fn merge_stage_lands_an_index_only_conflict() {
    let repo = index_conflict_repo("doc", None);
    let root = repo.path();
    let work = lock_dir();
    let (main, branch) = (rev(root, "main"), rev(root, "loom/s1"));

    let result = merge_stage("s1", "main", root, work.path(), MergeGate::Enforce).unwrap();

    assert!(matches!(result, MergeResult::Success { .. }), "{result:?}");
    let parents = git_out(root, &["rev-list", "--parents", "-n1", "main"]);
    let tip = rev(root, "main");
    assert_eq!(parents, format!("{tip} {main} {branch}"));
    assert_eq!(
        index_in(root, &tip, "doc"),
        expected_index(root, &tip, "doc")
    );
    assert_eq!(git_out(root, &["status", "--porcelain"]), "");
}

/// Names of the `sharedindex.*` files in the repository's git directory.
fn shared_indexes(root: &Path) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(root.join(".git"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("sharedindex."))
        .collect();
    found.sort();
    found
}

#[test]
fn a_split_index_repository_gains_no_shared_index_file() {
    let repo = index_conflict_repo("doc", None);
    let root = repo.path();
    git_ok(root, &["config", "core.splitIndex", "true"]);
    let before = shared_indexes(root);

    resolved_tree(root);

    assert_eq!(shared_indexes(root), before);
}

/// `git mktree` over `entries`, one `ls-tree` line each.
fn mktree(root: &Path, entries: &[String]) -> String {
    let mut input = entries.join("\n");
    input.push('\n');
    // Feed `mktree` from a file so `output()` owns the wait and no raw child exists.
    let mut stdin = tempfile::tempfile().unwrap();
    stdin.write_all(input.as_bytes()).unwrap();
    stdin.rewind().unwrap();
    let output = git_command(root)
        .arg("mktree")
        .stdin(Stdio::from(stdin))
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

/// A commit holding the tree of `commit` plus an empty `emptydir` subtree at
/// the root, with the given parents.
fn with_empty_dir(root: &Path, commit: &str, parents: &[&str]) -> String {
    let listing = git_out(root, &["ls-tree", &format!("{commit}^{{tree}}")]);
    let mut entries: Vec<String> = listing.lines().map(str::to_owned).collect();
    entries.push(format!("040000 tree {EMPTY_TREE}\temptydir"));
    let tree = mktree(root, &entries);
    let mut args = vec!["commit-tree", tree.as_str(), "-m", "with an empty dir"];
    for parent in parents {
        args.extend(["-p", parent]);
    }
    git_out(root, &args)
}

/// An empty subtree anywhere in the conflict tree is something `write-tree`
/// would drop, so the resolved tree would differ beyond `INDEX.md`. The
/// resolution is refused and the original conflict comes back; had it landed,
/// a non-recursive `diff-tree` would list only the `doc` chain and `emptydir`
/// would remain.
#[test]
fn an_empty_subtree_in_the_conflict_tree_stays_a_conflict() {
    let repo = index_conflict_repo("doc", None);
    let root = repo.path();
    let base = git_out(root, &["merge-base", "main", "loom/s1"]);
    let base = with_empty_dir(root, &base, &[]);
    let target = with_empty_dir(root, "main", &[&base]);
    let branch = with_empty_dir(root, "loom/s1", &[&base]);
    let expected = merge_tree(root, &target, &branch).unwrap();
    let TreeMerge::Conflict { tree, paths } = &expected else {
        panic!("the fixture must conflict, got {expected:?}");
    };
    assert_eq!(paths, &[index_path("doc")]);
    assert!(git_out(root, &["ls-tree", tree]).contains("emptydir"));

    let merged = merge_tree_resolving_index(root, &target, &branch).unwrap();

    assert_eq!(merged, expected);
}

/// Git reports a directory `main` split in two only in a message; the index
/// conflict beside it must not be resolved away with it.
#[test]
fn a_conflict_told_only_in_a_message_keeps_the_index_conflict() {
    let repo = init_repo();
    let root = repo.path();
    for (name, from) in [("p1", 100), ("p2", 200), ("q1", 300), ("q2", 400)] {
        let lines: String = (from..from + 40).map(|n| format!("{n}\n")).collect();
        commit_file(root, &format!("lib/{name}"), &lines, name);
    }
    diverge_indexes(root, "doc");
    git_ok(root, &["checkout", "-q", "loom/s1"]);
    commit_file(root, "lib/new", "new\n", "new");
    git_ok(root, &["checkout", "-q", "main"]);
    for dir in ["x", "y"] {
        std::fs::create_dir(root.join(dir)).unwrap();
    }
    for (name, to) in [("p1", "x"), ("p2", "x"), ("q1", "y"), ("q2", "y")] {
        git_ok(
            root,
            &["mv", &format!("lib/{name}"), &format!("{to}/{name}")],
        );
    }
    git_ok(root, &["commit", "-q", "-m", "split lib"]);

    assert_conflict_unchanged(root, "split directory");
}
