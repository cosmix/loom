use std::path::{Path, PathBuf};

use crate::models::stage::Stage;

/// Most `--check` commands one fix request carries.
pub const MAX_FIX_CHECKS: usize = 8;
/// Longest `--check` command, in bytes.
pub const MAX_FIX_CHECK_BYTES: usize = 1024;

/// A relayed `loom subagents start`: the stage session asks for a fix unit
/// (common.md NL4, DP12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixRequest {
    /// The fix unit's id (`crate::units::queue::is_unit_id`).
    pub unit_id: String,
    /// The absolute brief path the session named; read under the stage
    /// worktree through `native_worker::admission::read_worktree_brief`.
    pub brief_path: PathBuf,
    /// sha256 of the brief as the session's command read it.
    pub brief_sha256: String,
    /// The session marked the fix mechanical: it starts on `haiku`.
    pub mechanical: bool,
    /// Commands that confirm the fix (DP4), in the order given.
    pub check: Vec<String>,
}

/// Why `check` cannot be a fix request's commands, or None. Real in the
/// skeleton. At most `MAX_FIX_CHECKS` commands; each one line (no `\n`,
/// `\r` or NUL), not blank after trimming, at most `MAX_FIX_CHECK_BYTES`.
/// The texts: "at most 8 --check commands may be given" and
/// "--check must be one line of 1 to 1024 bytes" (numbers from the constants).
/// The CLI, the relay payload decoder, the relay guard and `request_unit`
/// all call it, so the rule has one home.
pub fn check_refusal<S: AsRef<str>>(check: &[S]) -> Option<String> {
    if check.len() > MAX_FIX_CHECKS {
        return Some(format!(
            "at most {MAX_FIX_CHECKS} --check commands may be given"
        ));
    }
    for command in check {
        let command = command.as_ref();
        if command.len() > MAX_FIX_CHECK_BYTES
            || command.contains(['\n', '\r', '\0'])
            || command.trim().is_empty()
        {
            return Some(format!(
                "--check must be one line of 1 to {MAX_FIX_CHECK_BYTES} bytes"
            ));
        }
    }
    None
}

/// Adds a `fix` entry for `request` to the stage's queue. Called by the
/// inbox drain (`orchestrator/core/inbox_drain/worker_control.rs`) with the
/// stage admission lock held, after it checked that `session_id` owns the
/// stage and the stage is Executing. `Ok` is the id of the queued entry;
/// `Err` is the refusal the session reads.
pub fn request_unit(
    _work_dir: &Path,
    _stage: &Stage,
    _session_id: &str,
    _request: &FixRequest,
) -> Result<String, String> {
    todo!("replaced by stage dispatch")
}

#[cfg(test)]
#[path = "request_check_tests.rs"]
mod check_tests;
