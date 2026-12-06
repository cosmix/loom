//! Tests for wire paths.

use super::paths::{to_doc_rel, to_repo_rel};
use crate::fs::docs_root::DocsRoot;

#[test]
fn strips_only_the_leading_doc_directory() {
    assert_eq!(
        to_doc_rel("doc/plans/PLAN-x.md", &DocsRoot::default()),
        Some("plans/PLAN-x.md")
    );
    assert_eq!(to_doc_rel("doc/", &DocsRoot::default()), Some(""));
    assert_eq!(
        to_doc_rel("doc/doc/file.md", &DocsRoot::default()),
        Some("doc/file.md")
    );
    for path in ["", "doc", "docs/file.md", "/doc/file.md", "src/doc/file.md"] {
        assert_eq!(to_doc_rel(path, &DocsRoot::default()), None, "{path}");
    }
}

#[test]
fn repo_relative_paths_round_trip() {
    for path in ["", "plans/PLAN-x.md", "doc/file.md"] {
        let repo_rel = to_repo_rel(path, &DocsRoot::default());
        assert_eq!(repo_rel, format!("doc/{path}"));
        assert_eq!(to_doc_rel(&repo_rel, &DocsRoot::default()), Some(path));
    }
}

#[test]
fn a_docs_root_other_than_doc_is_the_one_stripped_and_restored() {
    let docs = DocsRoot::parse("docs").unwrap();
    assert_eq!(
        to_doc_rel("docs/plans/PLAN-x.md", &docs),
        Some("plans/PLAN-x.md")
    );
    assert_eq!(to_doc_rel("docs/", &docs), Some(""));
    for path in ["doc/plans/PLAN-x.md", "docs", "src/docs/file.md"] {
        assert_eq!(to_doc_rel(path, &docs), None, "{path}");
    }
    let repo_rel = to_repo_rel("plans/PLAN-x.md", &docs);
    assert_eq!(repo_rel, "docs/plans/PLAN-x.md");
    assert_eq!(to_doc_rel(&repo_rel, &docs), Some("plans/PLAN-x.md"));
}
