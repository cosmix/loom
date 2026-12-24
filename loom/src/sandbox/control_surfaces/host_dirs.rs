//! The denied directories loom creates before a session starts.
//!
//! The Linux sandbox holds a denied path that is absent with a mount point it
//! makes on the host at the first missing component: an empty read-only file
//! where the denied path itself is missing, an empty read-only directory where
//! a parent is. The file blocks whatever needs a directory there, for as long
//! as a command runs, or for good when the sandbox is killed. The directory
//! makes everything below the missing parent read-only for the session.
//!
//! The deny itself never depends on a creation here: one that fails is logged,
//! and the session starts with the mount point.

use anyhow::{Context, Result};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Component, Path};

use super::{ControlSurfaces, HOME_SURFACES};
use crate::fs::docs_root::DocsRoot;
use crate::git::worktree::{ensure_denied_dir, remove_sandbox_placeholder};

/// The catalog whose presence `SkillLayout::read` takes for the core layout
/// when the install recorded none.
const CLAUDE_CATALOG: &str = ".claude/loom-skill-catalog";
/// Where the install records the layout.
const INSTALL_RECORD: &str = ".claude/loom-install.toml";
/// The directory agy shares with the Gemini CLI, and the one that is agy's own.
const GEMINI: &str = ".gemini/";
const AGY_OWN: &str = ".gemini/antigravity-cli";

impl ControlSurfaces {
    /// Create each absent directory of [`HOME_SURFACES`] whose parent exists,
    /// so an application the operator does not use leaves nothing in the home.
    /// `~/.gemini` alone may be the Gemini CLI's: agy's directories in it need
    /// agy's own directory or `agy_installed`.
    ///
    /// The Codex skill directories are left out: most are absent under either
    /// skill layout, and the install replaces a file it finds at one. So are the
    /// denied files: no empty content is right for each of them.
    pub(crate) fn ensure_home_dirs(&self, agy_installed: bool) {
        let Some(home) = self.home.as_deref() else {
            return;
        };
        let uses_agy = agy_installed || home.join(AGY_OWN).is_dir();
        let dirs = HOME_SURFACES
            .iter()
            .filter_map(|surface| surface.strip_suffix("/**"));
        for dir in dirs {
            let path = home.join(dir);
            let used =
                path.parent().is_some_and(Path::is_dir) && (uses_agy || !dir.starts_with(GEMINI));
            let decides_layout = dir == CLAUDE_CATALOG && !home.join(INSTALL_RECORD).is_file();
            if !used || decides_layout {
                continue;
            }
            if let Err(error) = ensure_private_dir(&path) {
                tracing::warn!(error = %format!("{error:#}"), "could not create a directory that sessions deny");
            }
        }
    }
}

/// [`ensure_denied_dir`] with mode 0700: `~/.claude/projects` holds transcripts.
fn ensure_private_dir(path: &Path) -> Result<()> {
    remove_sandbox_placeholder(path)?;
    match std::fs::DirBuilder::new().mode(0o700).create(path) {
        Err(error) if error.kind() != std::io::ErrorKind::AlreadyExists => {
            Err(error).with_context(|| format!("cannot create {}", path.display()))
        }
        _ => Ok(()),
    }
}

/// [`ensure_denied_dir`] for a directory whose deny holds without it.
pub(super) fn try_ensure_denied_dir(path: &Path) {
    if let Err(error) = ensure_denied_dir(path) {
        tracing::warn!(error = %format!("{error:#}"), "could not create a directory that the session is denied");
    }
}

/// Create the knowledge directory of `docs_root` below `cwd` when `deny_write`
/// names it, as it does for every session that only reads knowledge. In a project
/// without one, the sandbox would hold its first missing parent read-only, and the
/// session could write nothing under the docs root. No other denied path is
/// created, another root's tree included.
pub(crate) fn ensure_denied_knowledge_dir(cwd: &Path, docs_root: &DocsRoot, deny_write: &[String]) {
    let knowledge = docs_root.knowledge();
    if !deny_write
        .iter()
        .any(|entry| Path::new(entry.trim()) == knowledge)
    {
        return;
    }
    if let Err(error) = ensure_dir_below(cwd, &knowledge) {
        tracing::warn!(error = %format!("{error:#}"), "could not create the knowledge directory that the session is denied");
    }
}

/// Create `relative` and its missing parents below `base`, through no link: a
/// component that is a link or a file ends the walk.
pub(crate) fn ensure_dir_below(base: &Path, relative: &Path) -> Result<()> {
    let target = base.join(relative);
    let mut path = base.to_path_buf();
    for component in relative.components() {
        match component {
            Component::CurDir => continue,
            Component::Normal(name) => path.push(name),
            _ => return Ok(()),
        }
        if path == target || path.symlink_metadata().is_err() {
            ensure_denied_dir(&path)?;
        }
        if !path.symlink_metadata().is_ok_and(|meta| meta.is_dir()) {
            return Ok(());
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "tests_host_dirs.rs"]
mod tests;
