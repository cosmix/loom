use std::path::Path;

use crate::plan_server::{request::QueryParams, wire::paths::to_doc_rel};
use crate::planning::{
    kinds::{self, DocKind},
    paths::check_relpath_syntax,
};

use super::{Target, TargetFrom};

impl Target {
    /// Classify a repository-relative document path under `doc/`.
    pub fn of_doc(repo_rel: &Path) -> Target {
        if let Some(feature) = kinds::feature_dir_name(repo_rel) {
            return Target::Feature(feature.to_owned());
        }
        match kinds::classify(repo_rel) {
            DocKind::Plan { feature: None, .. }
            | DocKind::Brief { .. }
            | DocKind::RunReview { .. } => Target::Standalone,
            _ => Target::ProjectWide,
        }
    }
}

/// Resolve the target from a request, using the same path and feature syntax as the handlers.
pub fn resolve(from: &TargetFrom, req_path: &str, query: &QueryParams) -> Option<Target> {
    match *from {
        TargetFrom::Query(name) => feature_target(query.get(name)?),
        TargetFrom::DocQuery(name) => doc_target(query.get(name)?),
        TargetFrom::RepoDocQuery(name) => doc_target(to_doc_rel(query.get(name)?)?),
        TargetFrom::PathTail(prefix) => feature_target(req_path.strip_prefix(prefix)?),
    }
}

fn feature_target(name: &str) -> Option<Target> {
    kinds::is_feature_name(name).then(|| Target::Feature(name.to_owned()))
}

fn doc_target(path: &str) -> Option<Target> {
    let repo_rel = check_relpath_syntax(path).ok()?;
    Some(Target::of_doc(&repo_rel))
}
