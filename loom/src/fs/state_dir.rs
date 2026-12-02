//! Resolution of the state directory (`.loom/work`) for a given base path.

use std::path::{Path, PathBuf};

use super::work_dir::WorkDir;

/// Resolve the state directory rooted at `base`, without requiring it to
/// already exist.
///
/// Same resolution as `resolve_work_dir` (`.loom/work`, whether or not it
/// exists yet) but for an explicit `base` rather than the current
/// directory, and for callers — `loom clean --state`, `loom init`'s
/// pre-run cleanup, `loom repair` — that need a path to check `.exists()` on
/// rather than an error when the workspace is missing.
pub fn resolve_state_dir(base: &Path) -> PathBuf {
    WorkDir::new(base)
        .map(|wd| wd.root().to_path_buf())
        .unwrap_or_else(|_| base.join(".loom").join("work"))
}
