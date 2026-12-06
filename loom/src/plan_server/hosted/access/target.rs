use std::path::Path;

use crate::fs::docs_root::DocsRoot;
use crate::plan_server::{request::QueryParams, wire::paths::to_doc_rel};
use crate::plan_session::scope::writes::{doc_owner, DocOwner};
use crate::planning::{kinds, paths::check_relpath_syntax};

use super::{Target, TargetFrom};

impl Target {
    /// Classify a repository-relative document path under the docs root `root`.
    pub fn of_doc(repo_rel: &Path, root: &DocsRoot) -> Target {
        match doc_owner(repo_rel, root) {
            DocOwner::Feature(feature) => Target::Feature(feature.to_owned()),
            DocOwner::Standalone => Target::Standalone,
            DocOwner::ProjectWide => Target::ProjectWide,
        }
    }
}

impl Target {
    /// Classify a document path the project itself stored or listed, where the project's docs
    /// root is not at hand: the root is the path's own first component. A path outside every
    /// docs root is project-wide. Paths from a request go through [`Target::of_doc`] with the
    /// resolved root instead.
    pub fn of_stored_doc(repo_rel: &Path) -> Target {
        match kinds::root_of(repo_rel) {
            Some(root) => Target::of_doc(repo_rel, &root),
            None => Target::ProjectWide,
        }
    }
}

/// Resolve the target from a request, using the same path and feature syntax as the handlers.
pub fn resolve(
    from: &TargetFrom,
    req_path: &str,
    query: &QueryParams,
    root: &DocsRoot,
) -> Option<Target> {
    match *from {
        TargetFrom::Query(name) => feature_target(query.get(name)?),
        TargetFrom::DocQuery(name) => doc_target(query.get(name)?, root),
        TargetFrom::RepoDocQuery(name) => doc_target(to_doc_rel(query.get(name)?, root)?, root),
        TargetFrom::PathTail(prefix) => feature_target(req_path.strip_prefix(prefix)?),
    }
}

fn feature_target(name: &str) -> Option<Target> {
    kinds::is_feature_name(name).then(|| Target::Feature(name.to_owned()))
}

fn doc_target(path: &str, root: &DocsRoot) -> Option<Target> {
    let repo_rel = check_relpath_syntax(path, root).ok()?;
    Some(Target::of_doc(&repo_rel, root))
}
