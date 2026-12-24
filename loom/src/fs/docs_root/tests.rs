//! Unit tests for the resolver branches the contract tests leave out.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use tempfile::TempDir;

use super::{
    docs_root_for, docs_root_preference, names_knowledge_dir, resolve_docs_root, DocsRoot,
    DocsRootError, DocsRootSource,
};

fn root(name: &str) -> DocsRoot {
    DocsRoot::parse(name).unwrap_or_else(|err| panic!("{name:?} must parse: {err}"))
}

fn write(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().expect("fixture parent")).expect("create fixture parent");
    fs::write(path, content).expect("write fixture file");
}

#[test]
fn shelf_paths_hang_off_the_root() {
    let docs = root("docs");
    assert_eq!(docs.path(), Path::new("docs"));
    assert_eq!(docs.plans(), Path::new("docs/plans"));
    assert_eq!(docs.knowledge(), Path::new("docs/loom/knowledge"));
    assert_eq!(docs.summaries(), Path::new("docs/loom/summaries"));
    assert_eq!(docs.product(), Path::new("docs/product"));
    assert_eq!(docs.prefix(), "docs/");
    assert_eq!(docs.knowledge_prefix(), "docs/loom/knowledge/");
    assert_eq!(DocsRoot::default().name(), "doc");
}

#[test]
fn dot_dot_and_trailing_dot_names_reject() {
    for name in [".", "..", "...", "doc..", "x..y", "..doc", "doc.", "a.b."] {
        let err = DocsRoot::parse(name).expect_err(name);
        assert!(
            matches!(err, DocsRootError::Invalid { .. }),
            "{name}: {err}"
        );
    }
    for name in ["doc.d", "a.b", ".docs", "Docs"] {
        assert_eq!(root(name).name(), name);
    }
}

#[test]
fn reserved_names_reject_in_any_case() {
    for name in [
        "LOOM",
        "Plans",
        "PRODUCT",
        ".Claude",
        ".CODEX",
        ".WorkTrees",
        ".Loom",
    ] {
        let err = DocsRoot::parse(name).expect_err(name);
        assert!(
            matches!(err, DocsRootError::Invalid { .. }),
            "{name}: {err}"
        );
    }
    assert_eq!(root(&"a".repeat(255)).name().len(), 255);
}

#[test]
fn existing_preference_directory_wins() {
    let repo = TempDir::new().expect("temp repo");
    fs::create_dir_all(repo.path().join("documentation")).expect("create preference dir");
    fs::create_dir_all(repo.path().join("docs")).expect("create docs dir");

    let resolved = resolve_docs_root(repo.path(), Some(&root("documentation"))).expect("resolve");

    assert_eq!(resolved.root, root("documentation"));
    assert_eq!(resolved.source, DocsRootSource::Preference);
    assert!(!resolved.mismatch);
}

#[test]
fn missing_preference_directory_is_the_fallback() {
    let repo = TempDir::new().expect("temp repo");

    let resolved = resolve_docs_root(repo.path(), Some(&root("documentation"))).expect("resolve");

    assert_eq!(resolved.root, root("documentation"));
    assert_eq!(resolved.source, DocsRootSource::Preference);
    assert!(
        !repo.path().join("documentation").exists(),
        "resolution creates nothing"
    );
}

#[test]
fn tree_without_preference_is_no_mismatch() {
    let repo = TempDir::new().expect("temp repo");
    write(
        &repo.path().join("docs/loom/knowledge/INDEX.md"),
        "# Index\n",
    );

    let resolved = resolve_docs_root(repo.path(), None).expect("resolve");

    assert_eq!(resolved.root, root("docs"));
    assert_eq!(resolved.source, DocsRootSource::Tree);
    assert!(!resolved.mismatch, "no preference means no mismatch");
    assert_eq!(resolved.preference, None);
}

#[test]
fn tree_matching_preference_is_no_mismatch() {
    let repo = TempDir::new().expect("temp repo");
    write(
        &repo.path().join("docs/loom/knowledge/INDEX.md"),
        "# Index\n",
    );

    let resolved = resolve_docs_root(repo.path(), Some(&root("docs"))).expect("resolve");

    assert_eq!(resolved.source, DocsRootSource::Tree);
    assert!(!resolved.mismatch);
}

/// Loom creates `<root>/loom/knowledge` empty for a session that is denied it.
#[test]
fn an_empty_knowledge_directory_does_not_hold_a_later_choice_back() {
    let repo = TempDir::new().expect("temp repo");
    fs::create_dir_all(repo.path().join("doc/loom/knowledge")).expect("create empty tree");
    write(
        &repo.path().join(".loom/work/config.toml"),
        "[docs]\nroot = \"docs\"\n",
    );

    assert_eq!(docs_root_for(repo.path()).expect("root"), root("docs"));

    // The retried stage's session has its own empty directory by now.
    fs::create_dir_all(repo.path().join("docs/loom/knowledge")).expect("create empty tree");
    assert_eq!(docs_root_for(repo.path()).expect("root"), root("docs"));
}

#[test]
fn an_empty_tree_beside_a_pulled_one_is_no_conflict() {
    let repo = TempDir::new().expect("temp repo");
    fs::create_dir_all(repo.path().join("doc/loom/knowledge")).expect("create empty tree");
    write(
        &repo.path().join("docs/loom/knowledge/INDEX.md"),
        "# Index\n",
    );

    let resolved = resolve_docs_root(repo.path(), None).expect("resolve");

    assert_eq!(resolved.root, root("docs"));
    assert_eq!(resolved.source, DocsRootSource::Tree);
}

#[test]
fn both_doc_and_docs_adopt_neither() {
    let repo = TempDir::new().expect("temp repo");
    fs::create_dir_all(repo.path().join("doc")).expect("create doc");
    fs::create_dir_all(repo.path().join("docs")).expect("create docs");

    let resolved = resolve_docs_root(repo.path(), None).expect("resolve");

    assert_eq!(resolved.root, DocsRoot::default());
    assert_eq!(resolved.source, DocsRootSource::Default);
}

#[test]
fn file_named_like_the_knowledge_dir_is_unsafe() {
    let repo = TempDir::new().expect("temp repo");
    write(&repo.path().join("doc/loom/knowledge"), "not a directory\n");

    match resolve_docs_root(repo.path(), None) {
        Err(DocsRootError::Unsafe { path }) => {
            assert_eq!(path, repo.path().join("doc/loom/knowledge"))
        }
        other => panic!("expected Unsafe, got {other:?}"),
    }
}

#[test]
fn symlinked_unrelated_entry_is_skipped() {
    let repo = TempDir::new().expect("temp repo");
    let outside = TempDir::new().expect("outside dir");
    fs::create_dir_all(outside.path().join("loom/knowledge")).expect("outside tree");
    symlink(outside.path(), repo.path().join("elsewhere")).expect("symlink");
    write(
        &repo.path().join("doc/loom/knowledge/INDEX.md"),
        "# Index\n",
    );

    let resolved = resolve_docs_root(repo.path(), None).expect("resolve");

    assert_eq!(resolved.root, DocsRoot::default());
    assert_eq!(resolved.source, DocsRootSource::Tree);
}

#[test]
fn missing_repo_root_resolves_to_default() {
    let repo = TempDir::new().expect("temp repo");
    let missing = repo.path().join("absent");

    let resolved = resolve_docs_root(&missing, None).expect("resolve");

    assert_eq!(resolved.source, DocsRootSource::Default);
}

#[test]
fn unparseable_project_config_counts_as_unset() {
    let repo = TempDir::new().expect("temp repo");
    write(
        &repo.path().join(".loom/work/config.toml"),
        "[docs\nroot = \"docs\"\n",
    );

    assert_eq!(docs_root_preference(repo.path()).expect("preference"), None);
    assert_eq!(
        docs_root_for(repo.path()).expect("root"),
        DocsRoot::default()
    );
}

#[test]
fn invalid_project_preference_is_an_error() {
    let repo = TempDir::new().expect("temp repo");
    write(
        &repo.path().join(".loom/work/config.toml"),
        "[docs]\nroot = \"../x\"\n",
    );

    let err = docs_root_preference(repo.path()).expect_err("invalid root");

    assert!(format!("{err:#}").contains("invalid docs root"), "{err:#}");
}

#[test]
fn docs_root_for_uses_the_project_preference() {
    let repo = TempDir::new().expect("temp repo");
    write(
        &repo.path().join(".loom/work/config.toml"),
        "[docs]\nroot = \"documentation\"\n",
    );
    fs::create_dir_all(repo.path().join("doc")).expect("unrelated doc");

    assert_eq!(
        docs_root_for(repo.path()).expect("root"),
        root("documentation")
    );
}

#[test]
fn names_knowledge_dir_matches_any_root() {
    for path in [
        "docs/loom/knowledge/INDEX.md",
        "/doc/loom/knowledge",
        "./x/loom/knowledge/a",
        "doc/loom/knowledge/",
    ] {
        assert!(names_knowledge_dir(path), "{path} names a knowledge dir");
    }
    for path in [
        "a/b/loom/knowledge",
        "../loom/knowledge",
        "doc/loom/knowledgebase",
        "doc/loom",
        "a*b/loom/knowledge",
        "",
    ] {
        assert!(!names_knowledge_dir(path), "{path} is not a knowledge dir");
    }
}
