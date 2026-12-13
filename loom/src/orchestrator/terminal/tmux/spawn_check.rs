use std::ffi::OsStr;

use anyhow::{Context, Result};

use super::{tmux_control_command_at, TMUX_PROBE_TIMEOUT};

/// Check the exit status of `new-session`, using stderr to explain a failure.
pub(crate) fn evaluate_new_session(socket: &str, status_success: bool, stderr: &str) -> Result<()> {
    if !status_success {
        anyhow::bail!("tmux new-session failed for socket '{socket}': {stderr}");
    }
    Ok(())
}

/// Verify that a successful `new-session` invocation created the requested
/// session. A passing probe reports any startup diagnostics as a warning.
pub(crate) fn confirm_session(
    program: &OsStr,
    socket: &str,
    session_name: &str,
    status_success: bool,
    stderr: &str,
) -> Result<()> {
    // Called through the parent so the re-export the module's docs link to stays used.
    super::evaluate_new_session(socket, status_success, stderr)?;

    // `=` matches the name exactly; a bare name also matches as a prefix.
    let target = format!("={session_name}");
    let mut command =
        tmux_control_command_at(program, &["-L", socket, "has-session", "-t", &target]);
    let probe = crate::process::run_bounded_output(
        &mut command,
        TMUX_PROBE_TIMEOUT,
        format!("tmux has-session ({socket})"),
    )
    .with_context(|| {
        format!("Failed to probe tmux session '{session_name}' on socket '{socket}'")
    })?;

    let stderr = stderr.trim();
    if !probe.status.success() {
        let probe_stderr = String::from_utf8_lossy(&probe.stderr);
        let probe_stderr = probe_stderr.trim_end();
        let startup_detail = if stderr.is_empty() {
            String::new()
        } else {
            format!(" (new-session said: {stderr})")
        };
        anyhow::bail!(
            "tmux has-session failed for '{session_name}' on socket '{socket}': {probe_stderr}{startup_detail}"
        );
    }

    if !stderr.is_empty() {
        tracing::warn!(socket = %socket, "tmux new-session on socket '{socket}' reported: {stderr}");
    }
    Ok(())
}
