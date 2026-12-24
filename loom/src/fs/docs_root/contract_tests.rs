//! Contract tests for the docs root resolver: name validation, tree detection
//! without following symlinks, the tree-over-preference-over-adoption order,
//! the two preference tiers and the remap line agents read.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use tempfile::TempDir;

use super::{
    docs_root_preference, docs_root_remap_line, resolve_docs_root, DocsRoot, DocsRootError,
    DocsRootSource,
};

fn mkdirs(repo: &Path, rel: &str) {
    fs::create_dir_all(repo.join(rel)).expect("create fixture directory");
}

fn write(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create fixture parent");
    }
    fs::write(path, content).expect("write fixture file");
}

fn root(name: &str) -> DocsRoot {
    DocsRoot::parse(name).unwrap_or_else(|err| panic!("{name:?} must parse: {err}"))
}

#[test]
fn docs_root_rejects_unsafe_names() {
    let long = "a".repeat(256);
    let rejected = [
        "..",
        ".",
        "",
        "a/b",
        "/abs",
        "a\\b",
        ".loom",
        ".git",
        ".GIT",
        ".worktrees",
        "plans",
        "doc\u{7}",
        "a*b",
        "my docs",
        "-x",
        long.as_str(),
    ];
    for name in rejected {
        match DocsRoot::parse(name) {
            Ok(parsed) => panic!("{name:?} must be rejected, got {parsed:?}"),
            Err(err) => assert!(
                err.to_string().contains("invalid docs root"),
                "rejection of {name:?} must say \"invalid docs root\": {err}"
            ),
        }
    }
    for name in ["docs", "documentation", ".docs", "api_docs-2"] {
        assert_eq!(root(name).name(), name, "{name:?} must round-trip");
    }
}

#[test]
fn existing_tree_wins_over_preference() {
    let repo = TempDir::new().expect("temp repo");
    write(
        &repo.path().join("doc/loom/knowledge/INDEX.md"),
        "# Index\n",
    );
    let preference = root("docs");

    let resolved = resolve_docs_root(repo.path(), Some(&preference)).expect("resolve");

    assert_eq!(resolved.root.name(), "doc", "the existing tree must win");
    assert_eq!(resolved.source, DocsRootSource::Tree);
    assert!(
        resolved.mismatch,
        "a tree naming another root is a mismatch"
    );
    assert_eq!(resolved.preference, Some(preference));
}

#[test]
fn two_trees_is_a_conflict() {
    let repo = TempDir::new().expect("temp repo");
    write(
        &repo.path().join("doc/loom/knowledge/INDEX.md"),
        "# Index\n",
    );
    write(
        &repo.path().join("docs/loom/knowledge/INDEX.md"),
        "# Index\n",
    );

    let err = match resolve_docs_root(repo.path(), None) {
        Ok(resolved) => panic!("two trees must conflict, got {resolved:?}"),
        Err(err) => err,
    };

    let text = err.to_string();
    assert!(text.contains("more than one loom docs root"), "{text}");
    assert!(text.contains("doc") && text.contains("docs"), "{text}");
    match err {
        DocsRootError::Conflict { roots } => {
            assert_eq!(roots, vec!["doc".to_string(), "docs".to_string()])
        }
        other => panic!("expected Conflict, got {other:?}"),
    }
}

#[test]
fn symlinked_root_is_not_a_tree() {
    let repo = TempDir::new().expect("temp repo");
    let outside = TempDir::new().expect("outside dir");
    mkdirs(outside.path(), "loom/knowledge");
    symlink(outside.path(), repo.path().join("docs")).expect("symlink docs");

    let resolved = resolve_docs_root(repo.path(), None).expect("resolve");

    assert_eq!(resolved.root.name(), "doc", "a symlinked docs is no tree");
    assert_eq!(resolved.source, DocsRootSource::Default);
}

fn assert_unsafe(repo: &Path, preference: Option<&DocsRoot>) {
    match resolve_docs_root(repo, preference) {
        Ok(resolved) => panic!("a symlinked root must be refused, got {resolved:?}"),
        Err(err) => assert!(
            err.to_string().contains("not a real directory"),
            "refusal must say \"not a real directory\": {err}"
        ),
    }
}

fn is_empty(dir: &Path) -> bool {
    fs::read_dir(dir)
        .expect("read outside dir")
        .next()
        .is_none()
}

#[test]
fn symlinked_chosen_root_is_refused() {
    let outside = TempDir::new().expect("outside dir");

    let preferred = TempDir::new().expect("temp repo");
    symlink(outside.path(), preferred.path().join("docs")).expect("symlink docs");
    assert_unsafe(preferred.path(), Some(&root("docs")));

    let adopted = TempDir::new().expect("temp repo");
    write(&adopted.path().join("docs/README.md"), "# Docs\n");
    symlink(outside.path(), adopted.path().join("docs/loom")).expect("symlink docs/loom");
    assert_unsafe(adopted.path(), None);

    assert!(
        is_empty(outside.path()),
        "resolution must create nothing outside the repository"
    );
}

#[test]
fn fresh_repo_adopts_existing_docs_dir() {
    let repo = TempDir::new().expect("temp repo");
    write(&repo.path().join("docs/README.md"), "# Docs\n");

    let resolved = resolve_docs_root(repo.path(), None).expect("resolve");

    assert_eq!(resolved.root.name(), "docs");
    assert_eq!(resolved.source, DocsRootSource::Adopted);
}

#[test]
fn preference_beats_unrelated_doc_dir() {
    let repo = TempDir::new().expect("temp repo");
    write(&repo.path().join("doc/README.md"), "# Doc\n");

    let resolved = resolve_docs_root(repo.path(), Some(&root("documentation"))).expect("resolve");

    assert_eq!(resolved.root.name(), "documentation");
    assert_eq!(resolved.source, DocsRootSource::Preference);
    assert!(!resolved.mismatch, "a preference in force is no mismatch");
}

#[test]
fn project_preference_overrides_user() {
    let user = TempDir::new().expect("user tier dir");
    let user_file = user.path().join("config.toml");
    write(&user_file, "[docs]\nroot = \"documentation\"\n");
    let _redirect = crate::user_config::redirect_user_config(user_file);

    let repo = TempDir::new().expect("temp repo");
    let project_file = repo.path().join(".loom/work/config.toml");
    write(&project_file, "[docs]\nroot = \"docs\"\n");

    let project = docs_root_preference(repo.path()).expect("read preference");
    assert_eq!(project, Some(root("docs")), "the project tier must win");

    fs::remove_file(&project_file).expect("remove project config");
    let user_only = docs_root_preference(repo.path()).expect("read preference");
    assert_eq!(
        user_only,
        Some(root("documentation")),
        "the user tier applies"
    );
}

#[test]
fn remap_line_only_for_non_default_root() {
    assert_eq!(docs_root_remap_line(&DocsRoot::default()), None);
    assert_eq!(
        docs_root_remap_line(&root("docs")).as_deref(),
        Some(
            "Docs root: this project keeps loom's docs under docs/. Read every doc/ path in \
             loom skills, agents and CLAUDE.md as docs/."
        )
    );
}
