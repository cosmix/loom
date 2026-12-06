//! The hosted write grant of a session: the documents its starter may edit right now.
//!
//! A hosted planner writes `writes.json` before the session launches and rewrites it after
//! every committed role or level change, so the guard, which reads it at each write, applies a
//! lowered role at the next write. A solo planner writes none, and the guard then leaves every
//! write to the session scope alone. The file is the server's: the guard refuses every write
//! into the session directory and the OS sandbox grants none there.

use std::path::Path;

use anyhow::{ensure, Context, Result};

use crate::fs::docs_root::DocsRoot;
use crate::fs::safe_fs::{safe_open_dirfd, safe_replace_outside_workdir};
use crate::fs::safe_read::{is_not_found, read_to_string_bounded};
use crate::plan_session::kind::SessionDir;
use crate::planning::kinds::{self, DocKind};
use crate::planning::paths::symlink_component;

pub const WRITES_FILE: &str = "writes.json";
const MAX_WRITES_BYTES: usize = 1024 * 1024;

/// The refusal for a feature or standalone document the starter's role does not let them edit.
pub const ROLE_TOO_LOW: &str = "Your role in this feature does not allow this.";
/// The refusal for a document outside every feature and standalone plan.
pub const READ_ONLY_DOCUMENT: &str = "Project-wide documents are read-only in the planner.";

/// Whose role decides a write to a document under the docs root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocOwner<'p> {
    Feature(&'p str),
    /// A plan outside every feature, its briefs and its run reviews.
    Standalone,
    ProjectWide,
}

/// Classify a repository-relative document path.
pub fn doc_owner<'p>(repo_rel: &'p Path, root: &DocsRoot) -> DocOwner<'p> {
    if let Some(feature) = kinds::feature_dir_name(repo_rel, root) {
        return DocOwner::Feature(feature);
    }
    match kinds::classify(repo_rel, root) {
        DocKind::Plan { feature: None, .. } | DocKind::Brief { .. } | DocKind::RunReview { .. } => {
            DocOwner::Standalone
        }
        _ => DocOwner::ProjectWide,
    }
}

/// What the starter may edit: the features they may edit documents in, and whether standalone
/// plans are theirs to edit. Project-wide documents are never writable.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WriteGrant {
    pub features: Vec<String>,
    pub standalone: bool,
}

impl WriteGrant {
    pub fn allows(&self, repo_rel: &Path, root: &DocsRoot) -> Result<(), String> {
        let allowed = match doc_owner(repo_rel, root) {
            DocOwner::Feature(name) => self.features.iter().any(|feature| feature == name),
            DocOwner::Standalone => self.standalone,
            DocOwner::ProjectWide => return Err(READ_ONLY_DOCUMENT.into()),
        };
        allowed.then_some(()).ok_or_else(|| ROLE_TOO_LOW.into())
    }
}

/// The session's grant, `None` when the planner wrote none (a solo session).
pub fn load(dir: &SessionDir) -> Result<Option<WriteGrant>> {
    let path = dir.path().join(WRITES_FILE);
    let text = match read_to_string_bounded(dir.path(), Path::new(WRITES_FILE), MAX_WRITES_BYTES) {
        Ok(text) => text,
        Err(error) if is_not_found(&error) => return Ok(None),
        Err(error) => return Err(error.context(format!("cannot read {}", path.display()))),
    };
    serde_json::from_str(&text)
        .map(Some)
        .with_context(|| format!("{} is not a write grant", path.display()))
}

/// Replace the session's grant atomically, so the guard never reads a partial one.
pub fn write(dir: &SessionDir, grant: &WriteGrant) -> Result<()> {
    let path = dir.path().join(WRITES_FILE);
    let bytes = serde_json::to_vec_pretty(grant)?;
    ensure!(
        bytes.len() <= MAX_WRITES_BYTES,
        "Write grant exceeds {MAX_WRITES_BYTES} bytes"
    );
    let _fd = safe_open_dirfd(dir.path())?;
    ensure!(
        symlink_component(dir.path(), Path::new(WRITES_FILE))?.is_none(),
        "Refusing a symlinked write grant"
    );
    safe_replace_outside_workdir(&path, dir.path(), &bytes)
        .with_context(|| format!("cannot write {}", path.display()))
}

#[cfg(test)]
#[path = "writes_tests.rs"]
mod tests;
