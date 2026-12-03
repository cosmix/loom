//! The absolute path of the running loom binary, which every built-in guard
//! registration runs.

use anyhow::{anyhow, Result};
use std::fmt::Display;
use std::io;
use std::path::PathBuf;

/// The running loom binary. There is no bare-`loom` fallback: a bare program
/// resolves through the session's own `PATH`, which can name another file.
pub(in crate::fs::permissions) fn loom_binary() -> Result<PathBuf> {
    resolve(std::env::current_exe())
}

/// `exe`, the answer of `current_exe`, as a path a registration can name:
/// absolute, UTF-8 so the command spells it exactly, and present on disk.
pub(super) fn resolve(exe: io::Result<PathBuf>) -> Result<PathBuf> {
    let path = installed(exe.map_err(|error| unresolved(&error))?);
    if !path.is_absolute() || path.to_str().is_none() {
        let reason = format!("`{}` is not an absolute UTF-8 path", path.display());
        return Err(unresolved(&reason));
    }
    if !path.exists() {
        let reason = format!("`{}` does not exist", path.display());
        return Err(unresolved(&reason));
    }
    Ok(path)
}

/// `current_exe` of a binary replaced on disk under the running process reads
/// `<path> (deleted)` on Linux; the binary now at `<path>` is the one to run.
///
/// Unlike `host_verify::runner::installed_binary`, on purpose: that one hands a
/// missing path to a spawn, which fails loudly. Here the path is written into
/// guard registrations, where a missing program exits 127 and every guard fails
/// open, so `resolve` refuses it.
fn installed(exe: PathBuf) -> PathBuf {
    exe.to_str()
        .and_then(|path| path.strip_suffix(" (deleted)"))
        .map(PathBuf::from)
        .filter(|path| path.exists())
        .unwrap_or(exe)
}

fn unresolved(error: &dyn Display) -> anyhow::Error {
    anyhow!(
        "cannot register the loom guards: the path of the running loom binary cannot be \
         resolved: {error}"
    )
}
