//! The agy run directory of a macOS launch; `macos_spec::agy_plan` builds
//! the agy half of its plan. A Seatbelt profile cannot remap a path,
//! so the boundary's `HOME` is the run directory `<agy root>/runs/<run id>`
//! (agy keeps its state in `HOME/.gemini`) and no stage cache is used. What
//! the profile grants beyond the shared rules (system and toolchain read
//! roots, map stores, the bridge port and the proxy socket), with what a
//! worker reaches through each:
//! - the worktree: read, and with a writable launch written below it; its
//!   node is read-only. `.git`, `.loom`, `.claude` and the launch's
//!   protected names (`.codex`, `.agents`, `.gemini`) are write-denied
//!   whether or not they exist, so no hook, rule or setting can be created
//!   there for a later run to load;
//! - the run directory: read and written below it (agy's state with the
//!   token copy and the rules file, conversations, logs, and the temp
//!   directory `tmp`); its node is read-only;
//! - the agy executable: read and run, the file alone;
//! - denied, read and write, after every allow: `$HOME/.gemini` and
//!   `$HOME/.config/antigravity` (the operator's own agy state) and the agy
//!   root (the login home, every other run directory and every lease), then
//!   the run directory is re-allowed below them;
//! - hidden, read and write: the state root `W/.loom/work`, `$HOME/.codex`
//!   and the system Codex configuration.
use std::path::Path;

use anyhow::{bail, Context, Result};

use super::super::macos_spec::MacPrivate;
use super::super::private_root::{root_kind, RootKind};
use super::super::BoundarySpec;

/// The canonical run directory of an agy launch, which must be the agy run
/// root `<agy root>/runs/<invocation>` that reclaim removes after release.
/// Nothing is created: the run's `RunHome` owns the directory.
pub(in super::super) fn agy_private(spec: &BoundarySpec, run_dir: &Path) -> Result<MacPrivate> {
    let canonical = run_dir
        .canonicalize()
        .with_context(|| format!("resolve the agy run directory {}", run_dir.display()))?;
    match root_kind(&canonical, &spec.invocation) {
        Ok((_, RootKind::Agy)) => Ok(MacPrivate::Agy { run_dir: canonical }),
        Ok((_, RootKind::Codex)) => bail!(
            "the agy run directory {} is not an agy/runs/<invocation> root",
            canonical.display()
        ),
        Err(error) => Err(error.into()),
    }
}
