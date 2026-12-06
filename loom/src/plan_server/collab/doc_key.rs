use std::path::{Component, Path};

use crate::fs::docs_root::DocsRoot;
use crate::planning::kinds::root_of;
use crate::planning::slug::{plan_slug, plan_state};

/// Key a plan by slug across lifecycle renames and moves between plan homes.
/// Other documents are keyed by their repository-relative path.
pub fn doc_key(rel: &Path) -> String {
    if root_of(rel).is_some_and(|root| plan_state(rel, &root).is_some()) {
        let slug = rel
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(plan_slug);
        if let Some(slug) = slug {
            return format!("plan:{slug}");
        }
    }
    format!("path:{}", rel.to_string_lossy())
}

/// Convert a repository-relative document path to the path used by live docs and versions.
/// A path with a parent, root or current-directory component is not a document path.
pub fn live_path<'a>(doc_path: &'a Path, root: &DocsRoot) -> Option<&'a Path> {
    let path = doc_path
        .strip_prefix(root.path())
        .ok()
        .filter(|path| !path.as_os_str().is_empty())?;
    path.components()
        .all(|part| matches!(part, Component::Normal(_)))
        .then_some(path)
}

/// [`live_path`] for a path the project stored or listed, where its docs root is not at hand:
/// the root is the path's own first component.
pub fn live_path_stored(doc_path: &Path) -> Option<&Path> {
    live_path(doc_path, &root_of(doc_path)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_live_path_rejects_components_that_leave_the_doc_folder() {
        for path in ["doc/../x", "doc/a/../../x", "doc/a/../b.md"] {
            assert_eq!(
                live_path(Path::new(path), &DocsRoot::default()),
                None,
                "{path}"
            );
        }
        assert_eq!(
            live_path(Path::new("doc/a/b.md"), &DocsRoot::default()),
            Some(Path::new("a/b.md"))
        );
    }
}
