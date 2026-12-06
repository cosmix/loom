//! Wire types: paths.

use crate::fs::docs_root::DocsRoot;

/// Convert a repo-relative document path to a doc-relative path.
pub fn to_doc_rel<'a>(repo_rel: &'a str, root: &DocsRoot) -> Option<&'a str> {
    repo_rel.strip_prefix(root.prefix().as_str())
}

/// Convert a doc-relative path to a repo-relative document path.
pub fn to_repo_rel(doc_rel: &str, root: &DocsRoot) -> String {
    format!("{}{doc_rel}", root.prefix())
}
