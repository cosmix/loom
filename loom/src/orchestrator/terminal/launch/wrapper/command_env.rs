//! What a session's Bash commands get beside claude's own environment.
//!
//! claude puts the script `CLAUDE_ENV_FILE` names ahead of every Bash command,
//! inside that command's sandbox. claude itself, its hooks, status line and MCP
//! servers run outside it and keep the wrapper's environment. The settings here
//! belong to the commands alone:
//!
//! - The stage cache's variables ([`SessionExports::commands`]): they name
//!   directories the session writes. A command that ran without the script
//!   would use the host's caches and fail on their being read-only.
//! - `PATH` with the stage's own install directories last
//!   ([`crate::stage_cache::TOOL_PATH_ENV`]), which the session also writes.
//! - `XDG_RUNTIME_DIR` below the session's scratch directory while the host's is
//!   read-only: sbt and .NET 10 create a directory in it and fail on every run
//!   otherwise. The relay hook derives the scratch root from the host's value,
//!   and claude reaches the clipboard and audio through it, so the wrapper's
//!   export stays. A command that runs without a sandbox can write the host's
//!   directory and keeps it.
//!
//! [`SessionExports::commands`]: crate::stage_cache::session::SessionExports::commands

use crate::fs::safe_replace::publish_in_dir;
use anyhow::{Context, Result};
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};

use super::super::pid_tracking::{command_env_path, wrappers_dir};

/// Follows the exports. Run by bash or zsh, whichever runs the operator's
/// commands. claude passes the text on inside the quoted command line, so it
/// stays short and holds no single quote. A relative `WAYLAND_DISPLAY` is
/// looked up in `XDG_RUNTIME_DIR`, so it is made absolute first.
const SCRIPT: &str = r#"if [ -n "${LOOM_TOOL_PATH:-}" ]; then
    export PATH="${PATH:+$PATH:}$LOOM_TOOL_PATH"
fi
if [ -n "${XDG_RUNTIME_DIR:-}" ] && [ ! -w "$XDG_RUNTIME_DIR" ] &&
    [ -n "${LOOM_SCRATCH_DIR:-}" ] &&
    mkdir -p -m 700 "$LOOM_SCRATCH_DIR/run" 2>/dev/null; then
    case "${WAYLAND_DISPLAY:-}" in
        "" | /*) ;;
        *) export WAYLAND_DISPLAY="$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" ;;
    esac
    export XDG_RUNTIME_DIR="$LOOM_SCRATCH_DIR/run"
fi
"#;

/// Readable by the operator alone and writable by nobody: a hook that appends to
/// the file `CLAUDE_ENV_FILE` names is refused instead of changing what every
/// later command runs first.
const MODE: u32 = 0o400;

/// Write the script of the session `pid_key` beside its wrapper, where no
/// session can write, with `exports` ahead of the fixed part. Returns its path.
pub(super) fn write(work_dir: &Path, pid_key: &str, exports: &str) -> Result<PathBuf> {
    let path = command_env_path(work_dir, pid_key);
    let publish = || -> Result<()> {
        let dir: OwnedFd = std::fs::File::open(wrappers_dir(work_dir))?.into();
        let name = path.file_name().context("the script has no name")?;
        let script = format!("{exports}{SCRIPT}");
        publish_in_dir(&dir, name, script.as_bytes(), MODE, true)
    };
    publish().with_context(|| format!("Failed to write {}", path.display()))?;
    Ok(path)
}

#[cfg(test)]
#[path = "tests_command_env.rs"]
mod tests;
