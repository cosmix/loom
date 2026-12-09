//! Frozen contracts of `merge_tree_resolving_index`: a conflict confined to
//! the generated knowledge `INDEX.md` merges clean with the index regenerated
//! from the merged tree's raw blobs; every other conflict stays as
//! `merge_tree` reports it.

use std::path::Path;

use super::test_support::{
    commit_file, git_ok, git_out, init_repo, isolated_git, rev, snapshot, stage_branch,
};
use super::{merge_tree, merge_tree_resolving_index, TreeMerge};
use crate::fs::knowledge::index::generate_index;
use tempfile::TempDir;

const KNOWLEDGE: &str = "doc/loom/knowledge";
const INDEX: &str = "doc/loom/knowledge/INDEX.md";
const ARCHITECTURE: &str = "doc/loom/knowledge/architecture.md";
const ALPHA: &str = "doc/loom/knowledge/patterns/alpha.md";
const BETA: &str = "doc/loom/knowledge/patterns/beta.md";

/// Commit `INDEX.md` regenerated over the checkout's knowledge directory.
fn commit_index(root: &Path) {
    let index = generate_index(&root.join(KNOWLEDGE)).expect("generate the index");
    commit_file(root, INDEX, &index, "regenerate index");
}

/// Commit every `(path, text)` pair on the current branch.
fn commit_all(root: &Path, files: &[(&str, &str)]) {
    for (path, text) in files {
        commit_file(root, path, text, &format!("edit {path}"));
    }
}

/// `main` holds `*.md ident`, a tier-1 file and its index. `loom/s1` adds
/// topic alpha (whose blurb holds `$Id$`), `main` adds topic beta; each side
/// commits its `extra` files, then its regenerated index.
fn knowledge_repo(branch_extra: &[(&str, &str)], main_extra: &[(&str, &str)]) -> TempDir {
    let repo = init_repo();
    let root = repo.path();
    commit_file(root, ".gitattributes", "*.md ident\n", "attributes");
    commit_file(
        root,
        ARCHITECTURE,
        "# Architecture\n\n> Tier one.\n",
        "tier 1",
    );
    commit_index(root);

    git_ok(root, &["checkout", "-q", "-b", "loom/s1", "main"]);
    let alpha = "# Alpha\n\n> Alpha topic $Id$ marker.\n\nBody.\n";
    commit_file(root, ALPHA, alpha, "alpha");
    commit_all(root, branch_extra);
    commit_index(root);

    git_ok(root, &["checkout", "-q", "main"]);
    commit_file(root, BETA, "# Beta\n\n> Beta topic.\n", "beta");
    commit_all(root, main_extra);
    commit_index(root);
    repo
}

/// Raw stdout of a git command, never trimmed.
fn git_bytes(root: &Path, args: &[&str]) -> Vec<u8> {
    let output = isolated_git(root, args);
    assert!(output.status.success(), "git {args:?} failed: {output:?}");
    output.stdout
}

/// Write the regular files under `doc/loom/knowledge` of `tree` into a fresh
/// directory, from raw blobs.
fn materialise_knowledge(root: &Path, tree: &str) -> TempDir {
    let out = TempDir::new().unwrap();
    let listing = git_out(root, &["ls-tree", "-r", "-z", tree, "--", KNOWLEDGE]);
    for entry in listing.split('\0').filter(|entry| !entry.is_empty()) {
        let (meta, path) = entry.split_once('\t').expect("ls-tree entry");
        let fields: Vec<&str> = meta.split(' ').collect();
        if !matches!(fields[0], "100644" | "100755") {
            continue;
        }
        let relative = path
            .strip_prefix(KNOWLEDGE)
            .unwrap()
            .trim_start_matches('/');
        let target = out.path().join(relative);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(&target, git_bytes(root, &["cat-file", "blob", fields[2]])).unwrap();
    }
    out
}

/// Everything a resolver could write: HEAD, the refs, the index, the checkout.
type Observed = (String, String, String, (String, Vec<(String, Vec<u8>)>));

fn observe(root: &Path) -> Observed {
    (
        rev(root, "HEAD"),
        git_out(root, &["for-each-ref"]),
        git_out(root, &["ls-files", "-s"]),
        snapshot(root),
    )
}

/// The resolved `INDEX.md` equals `generate_index` over the resolved tree's
/// own knowledge files, byte for byte, and carries both rows unexpanded.
fn assert_index_regenerated(root: &Path, tree: &str) {
    let resolved = git_bytes(root, &["show", &format!("{tree}:{INDEX}")]);
    let files = materialise_knowledge(root, tree);
    let expected = generate_index(files.path()).expect("generate over the merged tree");
    let resolved = String::from_utf8(resolved).expect("utf-8 index");
    assert_eq!(
        resolved, expected,
        "INDEX.md must be regenerated from the merged tree"
    );
    assert!(
        resolved.contains("alpha") && resolved.contains("beta"),
        "{resolved}"
    );
    assert!(
        resolved.contains("$Id$"),
        "the blurb must stay unexpanded: {resolved}"
    );
    assert!(
        !resolved.contains("$Id:"),
        "ident expanded the blurb: {resolved}"
    );
    assert!(
        !resolved.lines().any(|line| line.starts_with("<<<<<<<")),
        "conflict markers left in the index: {resolved}"
    );
}

#[test]
fn index_only_conflict_merges_clean() {
    let repo = knowledge_repo(&[], &[]);
    let root = repo.path();
    let untracked = root.join("docs/loom/knowledge/architecture.md");
    std::fs::create_dir_all(untracked.parent().unwrap()).unwrap();
    std::fs::write(&untracked, "# Second root\n").unwrap();

    let TreeMerge::Conflict {
        tree: conflict_tree,
        paths,
    } = merge_tree(root, "main", "loom/s1").unwrap()
    else {
        panic!("the fixture must conflict on the index");
    };
    assert_eq!(
        paths,
        [INDEX],
        "the fixture must conflict on the index alone"
    );
    let before = observe(root);

    let merged = merge_tree_resolving_index(root, "main", "loom/s1").unwrap();

    let TreeMerge::Clean { tree } = merged else {
        panic!("an index-only conflict must merge clean, got {merged:?}");
    };
    assert_index_regenerated(root, &tree);
    let changed = git_out(
        root,
        &["diff-tree", "-r", "--name-only", &conflict_tree, &tree],
    );
    assert_eq!(
        changed, INDEX,
        "only INDEX.md may differ from the conflict tree"
    );
    assert!(
        observe(root) == before,
        "the resolver wrote the checkout, the index or a ref"
    );
}

#[test]
fn conflict_beside_index_stays_a_conflict() {
    let both = knowledge_repo(
        &[(ARCHITECTURE, "# Architecture\n\n> Branch.\n")],
        &[(ARCHITECTURE, "# Architecture\n\n> Main.\n")],
    );
    let merged = merge_tree_resolving_index(both.path(), "main", "loom/s1").unwrap();
    let TreeMerge::Conflict { paths, .. } = &merged else {
        panic!("a conflict beside the index must stay a conflict, got {merged:?}");
    };
    assert!(
        paths.iter().any(|path| path == INDEX) && paths.iter().any(|path| path == ARCHITECTURE),
        "{paths:?}"
    );

    let cases = [
        ("a source conflict", source_conflict_repo(), "src/lib.rs"),
        (
            "a nested INDEX.md",
            nested_index_repo(),
            "doc/loom/knowledge/architecture/INDEX.md",
        ),
        ("a deleted index", deleted_index_repo(), INDEX),
        ("two knowledge roots", two_roots_repo(), INDEX),
        ("a mode change", mode_change_repo(), INDEX),
    ];
    for (label, repo, conflicted) in cases {
        let expected = merge_tree(repo.path(), "main", "loom/s1").unwrap();
        let TreeMerge::Conflict { paths, .. } = &expected else {
            panic!("{label}: the fixture must conflict, got {expected:?}");
        };
        assert_eq!(paths, &[conflicted], "{label}: fixture precondition");
        let merged = merge_tree_resolving_index(repo.path(), "main", "loom/s1").unwrap();
        assert_eq!(
            merged, expected,
            "{label}: the conflict must come back unchanged"
        );
    }
}

fn source_conflict_repo() -> TempDir {
    let repo = init_repo();
    let root = repo.path();
    commit_file(root, "src/lib.rs", "base\n", "base");
    stage_branch(root, "s1", &[("src/lib.rs", "branch\n")]);
    commit_file(root, "src/lib.rs", "main\n", "main");
    repo
}

fn nested_index_repo() -> TempDir {
    let nested = "doc/loom/knowledge/architecture/INDEX.md";
    let repo = init_repo();
    let root = repo.path();
    commit_file(root, ARCHITECTURE, "# Architecture\n", "tier 1");
    commit_file(root, nested, "base\n", "nested");
    commit_index(root);
    stage_branch(root, "s1", &[(nested, "branch\n")]);
    commit_file(root, nested, "main\n", "main");
    repo
}

fn deleted_index_repo() -> TempDir {
    let repo = init_repo();
    let root = repo.path();
    commit_file(root, ARCHITECTURE, "# Architecture\n", "tier 1");
    commit_index(root);
    git_ok(root, &["checkout", "-q", "-b", "loom/s1", "main"]);
    git_ok(root, &["rm", "-q", "--", INDEX]);
    git_ok(root, &["commit", "-q", "-m", "delete index"]);
    git_ok(root, &["checkout", "-q", "main"]);
    commit_file(root, BETA, "# Beta\n\n> Beta topic.\n", "beta");
    commit_index(root);
    repo
}

fn two_roots_repo() -> TempDir {
    knowledge_repo(
        &[("docs/loom/knowledge/architecture.md", "# Second root\n")],
        &[],
    )
}

/// `loom/s1` edits INDEX.md and makes it executable; `main` edits it at 100644.
fn mode_change_repo() -> TempDir {
    let repo = knowledge_repo(&[], &[]);
    let root = repo.path();
    git_ok(root, &["checkout", "-q", "loom/s1"]);
    std::fs::write(root.join(INDEX), "# Branch index\n").unwrap();
    let executable = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    std::fs::set_permissions(root.join(INDEX), executable).unwrap();
    git_ok(root, &["add", "--", INDEX]);
    git_ok(root, &["commit", "-q", "-m", "executable index"]);
    git_ok(root, &["checkout", "-q", "main"]);
    let mode = git_out(root, &["ls-tree", "loom/s1", "--", INDEX]);
    assert!(mode.starts_with("100755"), "fixture precondition: {mode}");
    repo
}
