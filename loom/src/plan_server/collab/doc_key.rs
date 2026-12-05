use std::path::{Component, Path};

use crate::planning::slug::{plan_slug, plan_state};

/// Key a plan by slug across lifecycle renames and moves between plan homes.
/// Other documents are keyed by their repository-relative path.
pub fn doc_key(rel: &Path) -> String {
    if plan_state(rel).is_some() {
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
pub fn live_path(doc_path: &Path) -> Option<&Path> {
    let path = doc_path
        .strip_prefix("doc")
        .ok()
        .filter(|path| !path.as_os_str().is_empty())?;
    path.components()
        .all(|part| matches!(part, Component::Normal(_)))
        .then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_live_path_rejects_components_that_leave_the_doc_folder() {
        for path in ["doc/../x", "doc/a/../../x", "doc/a/../b.md"] {
            assert_eq!(live_path(Path::new(path)), None, "{path}");
        }
        assert_eq!(
            live_path(Path::new("doc/a/b.md")),
            Some(Path::new("a/b.md"))
        );
    }
}
