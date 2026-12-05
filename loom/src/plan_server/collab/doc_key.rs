use std::path::Path;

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
pub fn live_path(doc_path: &Path) -> Option<&Path> {
    doc_path
        .strip_prefix("doc")
        .ok()
        .filter(|path| !path.as_os_str().is_empty())
}
