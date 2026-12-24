//! Foreground Claude session driver: spawn, marker-based completion
//! detection, and idle-session teardown. Shared by `loom pressure` and
//! `loom knowledge bootstrap`.

mod bound;
#[cfg(test)]
mod stall_tests;

use anyhow::{Context, Result};
use std::ffi::OsString;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use super::idle::StepStalled;
use bound::StepBound;

/// Environment variable enabling Claude Code's agent-teams feature.
pub(crate) const AGENT_TEAMS_ENV: &str = "CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS";

/// What to do after a child process exits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExitAction {
    /// Exit 0 — proceed to the next step.
    Continue,
    /// User interrupt (130/2) or signal-killed child (no code) — abort cleanly.
    Abort,
    /// Other non-zero — warn and continue.
    Warn,
}

/// Outcome of a foreground Claude step.
#[derive(Debug)]
pub(crate) enum ClaudeOutcome {
    /// The agent signalled completion (the marker appeared) and the driver
    /// terminated the idle session. Always treated as success.
    Completed,
    /// The process exited on its own — the user exited manually (typically
    /// code 0) or Claude crashed/was interrupted. Classified via [`ExitAction`].
    Exited(ExitStatus),
}

/// How often to poll for the completion marker / child exit.
const POLL_INTERVAL_MS: u64 = 300;
/// Grace period after SIGTERM before escalating to SIGKILL.
const TERM_GRACE_MS: u64 = 4000;

/// Classify a finished child process for pipeline control.
pub(crate) fn classify_exit(status: ExitStatus) -> ExitAction {
    classify_code(status.code())
}

/// Pure classification of a child exit code (`None` = killed by a signal).
fn classify_code(code: Option<i32>) -> ExitAction {
    match code {
        Some(0) => ExitAction::Continue,
        // Ctrl+C (130/2) or signal-killed (no code) → abort the whole pipeline.
        None | Some(130) | Some(2) => ExitAction::Abort,
        Some(_) => ExitAction::Warn,
    }
}

/// Send SIGTERM to a process, ignoring "already gone".
fn send_sigterm(pid: u32) {
    use nix::sys::signal::{kill, Signal};
    use nix::unistd::Pid;
    let _ = kill(Pid::from_raw(pid as i32), Signal::SIGTERM);
}

/// Ensure the marker's parent directory exists so neither clearing the stale
/// marker nor the session's completion touch can fail on a missing directory.
fn ensure_marker_dir(marker: &Path) -> Result<()> {
    match marker.parent() {
        Some(parent) => std::fs::create_dir_all(parent)
            .with_context(|| format!("failed to create marker dir {}", parent.display())),
        None => Ok(()),
    }
}

/// Delete a file, treating "not found" as success.
pub(crate) fn remove_if_exists(path: &Path) -> Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e).with_context(|| format!("failed to delete {}", path.display())),
    }
}

/// [`super::run_foreground`], or with an `env` [`super::run_foreground_isolated`],
/// once the configured `limit` has been read.
pub(super) fn run_foreground_within(
    claude_path: &Path,
    cwd: &Path,
    args: &[String],
    marker: &Path,
    env: Option<&[(OsString, OsString)]>,
    limit: Duration,
) -> Result<ClaudeOutcome> {
    let bound = StepBound::for_claude_session(limit, cwd);
    run_foreground_with(claude_path, cwd, args, marker, env, &bound)
}

/// [`run_foreground_within`] under an explicit `bound`.
fn run_foreground_with(
    claude_path: &Path,
    cwd: &Path,
    args: &[String],
    marker: &Path,
    env: Option<&[(OsString, OsString)]>,
    bound: &StepBound,
) -> Result<ClaudeOutcome> {
    // Clear any stale marker from a previous step before spawning. Its parent
    // may not exist yet; this driver runs unsandboxed, so it can create it.
    ensure_marker_dir(marker)?;
    remove_if_exists(marker)?;

    let spawned_at = SystemTime::now();
    let mut child = spawn_foreground(claude_path, cwd, args, env)?;
    let mut probe = bound.start(Instant::now(), spawned_at);

    let outcome = loop {
        // The agent exited on its own (manual exit, crash, or Ctrl-C) — but
        // the marker wins over the exit code if it is already on disk,
        // because touching it is the session's final action.
        if let Some(status) = child.try_wait().context("failed to poll claude")? {
            break if marker.exists() {
                ClaudeOutcome::Completed
            } else {
                ClaudeOutcome::Exited(status)
            };
        }
        // The agent signalled completion → terminate the idle session.
        if marker.exists() {
            terminate_idle_session(&mut child)?;
            break ClaudeOutcome::Completed;
        }
        if let Some(idle) = probe.poll(Instant::now()) {
            terminate_idle_session(&mut child)?;
            // The session may have signalled completion while it was being stopped.
            if marker.exists() {
                break ClaudeOutcome::Completed;
            }
            return Err(anyhow::Error::new(StepStalled {
                step: "the claude session".to_owned(),
                idle,
            }));
        }
        thread::sleep(Duration::from_millis(POLL_INTERVAL_MS));
    };

    remove_if_exists(marker)?;
    Ok(outcome)
}

/// Spawn the session with inherited stdio, `AGENT_TEAMS_ENV=1` and cwd `cwd`.
/// `env` replaces the whole environment; without one the session inherits
/// loom's, plus the sign-in variables.
fn spawn_foreground(
    claude_path: &Path,
    cwd: &Path,
    args: &[String],
    env: Option<&[(OsString, OsString)]>,
) -> Result<Child> {
    let mut cmd = Command::new(claude_path);
    cmd.args(args);
    match env {
        Some(env) => {
            cmd.env_clear()
                .envs(env.iter().map(|(name, value)| (name, value)));
        }
        None => crate::process::sign_in::apply(&mut cmd),
    }
    cmd.env(AGENT_TEAMS_ENV, "1");
    cmd.current_dir(cwd);
    cmd.stdin(Stdio::inherit());
    cmd.stdout(Stdio::inherit());
    cmd.stderr(Stdio::inherit());
    crate::process::spawn_retrying_text_busy(&mut cmd).context("failed to spawn claude")
}

/// Terminate an idle child: SIGTERM, then poll for up to [`TERM_GRACE_MS`] for
/// it to exit on its own, falling back to SIGKILL — mirroring how the loom
/// daemon terminates a session whose stage has completed. Split out of
/// [`run_foreground_with`] purely to keep that function under the maintainability
/// line limit.
fn terminate_idle_session(child: &mut Child) -> Result<()> {
    send_sigterm(child.id());
    let grace = Duration::from_millis(TERM_GRACE_MS);
    let reaped =
        crate::process::wait_with_deadline(child, grace).context("failed to poll claude")?;
    if reaped.is_none() {
        let _ = child.kill();
        let _ = child.wait();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::claude::run_foreground;
    use std::path::PathBuf;
    use tempfile::TempDir;

    #[test]
    fn run_foreground_completes_when_marker_appears() {
        let temp = TempDir::new().unwrap();
        let marker = temp.path().join("marker.done");
        let args = vec![
            "-c".to_string(),
            "touch \"$0\"; exec sleep 30".to_string(),
            marker.to_string_lossy().into_owned(),
        ];
        let start = std::time::Instant::now();
        let outcome = run_foreground(Path::new("/bin/sh"), temp.path(), &args, &marker).unwrap();
        assert!(matches!(outcome, ClaudeOutcome::Completed));
        assert!(!marker.exists());
        assert!(start.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn run_foreground_reports_self_exit() {
        let temp = TempDir::new().unwrap();
        let marker = temp.path().join("marker.done");
        let args = vec!["-c".to_string(), "exit 3".to_string()];
        let outcome = run_foreground(Path::new("/bin/sh"), temp.path(), &args, &marker).unwrap();
        match outcome {
            ClaudeOutcome::Exited(status) => assert_eq!(status.code(), Some(3)),
            ClaudeOutcome::Completed => panic!("expected Exited, got Completed"),
        }
    }

    #[test]
    fn run_foreground_clears_stale_marker() {
        let temp = TempDir::new().unwrap();
        let marker = temp.path().join("marker.done");
        std::fs::write(&marker, "stale").unwrap();
        let args = vec!["-c".to_string(), "exit 0".to_string()];
        let outcome = run_foreground(Path::new("/bin/sh"), temp.path(), &args, &marker).unwrap();
        match outcome {
            ClaudeOutcome::Exited(status) => assert_eq!(status.code(), Some(0)),
            ClaudeOutcome::Completed => {
                panic!("stale marker should have been cleared before spawn")
            }
        }
    }

    #[test]
    fn test_ensure_marker_dir_creates_parent_and_is_idempotent() {
        let temp = TempDir::new().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let marker = root
            .join(".loom")
            .join("work")
            .join("pressure")
            .join("claude-1.done");
        assert!(!marker.parent().unwrap().exists());

        ensure_marker_dir(&marker).unwrap();
        assert!(marker.parent().unwrap().is_dir());

        // Idempotent: calling again on an already-existing dir is still Ok.
        ensure_marker_dir(&marker).unwrap();
        assert!(marker.parent().unwrap().is_dir());
    }

    #[test]
    fn test_classify_code_all_arms() {
        assert_eq!(classify_code(Some(0)), ExitAction::Continue);
        assert_eq!(classify_code(Some(130)), ExitAction::Abort);
        assert_eq!(classify_code(Some(2)), ExitAction::Abort);
        assert_eq!(classify_code(None), ExitAction::Abort); // signal-killed
        assert_eq!(classify_code(Some(1)), ExitAction::Warn);
        assert_eq!(classify_code(Some(42)), ExitAction::Warn);
    }

    #[test]
    fn run_foreground_sets_cwd_and_agent_teams_env() {
        let temp = TempDir::new().unwrap();
        let cwd = temp.path().canonicalize().unwrap();
        let marker = cwd.join("marker.done");
        let args = vec![
            "-c".to_string(),
            "pwd > \"$0.env\"; printenv CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS >> \"$0.env\"; \
             touch \"$0\"; exec sleep 30"
                .to_string(),
            marker.to_string_lossy().into_owned(),
        ];
        let outcome = run_foreground(Path::new("/bin/sh"), &cwd, &args, &marker).unwrap();
        assert!(matches!(outcome, ClaudeOutcome::Completed));

        let env_path = PathBuf::from(format!("{}.env", marker.display()));
        let contents = std::fs::read_to_string(&env_path).unwrap();
        let mut lines = contents.lines();
        assert_eq!(lines.next(), Some(cwd.to_string_lossy().as_ref()));
        assert_eq!(lines.next(), Some("1"));
    }

    #[test]
    fn run_foreground_marker_then_exit_is_completed() {
        let temp = TempDir::new().unwrap();
        let marker = temp.path().join("marker.done");
        let args = vec![
            "-c".to_string(),
            "touch \"$0\"; exit 0".to_string(),
            marker.to_string_lossy().into_owned(),
        ];
        let outcome = run_foreground(Path::new("/bin/sh"), temp.path(), &args, &marker).unwrap();
        assert!(matches!(outcome, ClaudeOutcome::Completed));
        assert!(!marker.exists());
    }

    #[test]
    fn run_foreground_marker_then_nonzero_exit_is_completed() {
        let temp = TempDir::new().unwrap();
        let marker = temp.path().join("marker.done");
        let args = vec![
            "-c".to_string(),
            "touch \"$0\"; exit 3".to_string(),
            marker.to_string_lossy().into_owned(),
        ];
        let outcome = run_foreground(Path::new("/bin/sh"), temp.path(), &args, &marker).unwrap();
        assert!(matches!(outcome, ClaudeOutcome::Completed));
        assert!(!marker.exists());
    }
}
