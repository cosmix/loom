//! The tmux backend's session lifecycle.
//!
//! The free functions this drives — the argv builder, the spawn, the abort and
//! teardown helpers — stay in the parent module, which owns the tmux protocol
//! itself. This file owns only the backend's session lifecycle.

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::models::session::{Session, SessionType};
use crate::models::stage::Stage;
use crate::models::worktree::Worktree;
use crate::orchestrator::terminal::backend::{require_tmux, tmux_on_path};

use super::history::save_history;
use super::launch;
use super::{
    abort_tmux_spawn, await_tmux_session_pid, socket_name, spawn_in_tmux, teardown_socket,
};

/// How often [`TmuxBackend::wait_session_gone`] probes a killed session.
const SESSION_GONE_POLL_INTERVAL: Duration = Duration::from_millis(50);

/// Tmux terminal backend — spawns sessions in headless tmux servers.
pub struct TmuxBackend {
    /// The `.loom/work` directory path, for PID tracking and session lookups.
    work_dir: PathBuf,
    tmux_available: fn() -> bool,
}

impl TmuxBackend {
    /// Create a tmux backend. The availability check runs before spawning.
    pub fn new(work_dir: PathBuf) -> Self {
        Self {
            work_dir,
            tmux_available: tmux_on_path,
        }
    }

    #[cfg(test)]
    pub(crate) fn with_tmux_probe(mut self, probe: fn() -> bool) -> Self {
        self.tmux_available = probe;
        self
    }

    /// Fail with [`TMUX_MISSING_MESSAGE`](crate::orchestrator::terminal::TMUX_MISSING_MESSAGE)
    /// when tmux is unavailable. Call this before publishing launch state.
    pub fn ensure_tmux(&self) -> Result<()> {
        require_tmux(self.tmux_available)
    }

    /// The one spawn seam: checks for tmux before `spawn` can write a
    /// wrapper or PID file. A failure after launch preparation may leave
    /// generated wrapper or settings files for the normal cleanup path.
    fn dispatch_spawn(
        &self,
        session: Session,
        spawn: impl FnOnce(&TmuxBackend, Session) -> Result<Session>,
    ) -> Result<Session> {
        self.ensure_tmux()?;
        let session_id = session.id.clone();
        spawn(self, session)
            .with_context(|| format!("tmux spawn failed for session '{session_id}'"))
    }

    /// Unified spawn for every tmux session type.
    ///
    /// # Every post-preparation failure MUST clean up
    ///
    /// Once `prepare_session_launch` returns, a wrapper script and a PID-file
    /// slot exist; once `spawn_in_tmux` starts talking to tmux, a server and a
    /// real claude process may exist even on the failure paths — `has-session`
    /// can fail after `new-session` created the session, and
    /// `evaluate_new_session` rejects an exit-0 spawn whose stderr carried
    /// nothing worse than a `~/.tmux.conf` warning.
    ///
    /// Returning without teardown leaves a Claude process editing the
    /// worktree after the tmux backend has reported failure. A stale
    /// PID file can then make later liveness checks mistake it for the active
    /// session.
    ///
    /// Hence one `abort` closure (`abort_tmux_spawn`), used by every error
    /// path below.
    fn spawn(
        &self,
        kind: SessionType,
        stage: &Stage,
        session: Session,
        signal_path: &Path,
        cwd: &Path,
        set_worktree_path: bool,
    ) -> Result<Session> {
        let (mut session, title, pid_key, wrapper_path) =
            launch::prepare_session_launch(&self.work_dir, kind, stage, session, signal_path, cwd)?;

        let socket = socket_name(&session);
        let abort = || abort_tmux_spawn(&self.work_dir, &socket, &pid_key);

        if let Err(err) = spawn_in_tmux(&socket, &title, cwd, &wrapper_path) {
            abort();
            return Err(err);
        }

        let pid = match await_tmux_session_pid(&self.work_dir, &pid_key, cwd, &session.id) {
            Ok(pid) => pid,
            Err(err) => {
                abort();
                return Err(err);
            }
        };

        if set_worktree_path {
            session.set_worktree_path(cwd.to_path_buf());
        }
        session.set_pid(pid);
        if let Err(err) = session.try_mark_running() {
            abort();
            return Err(err);
        }

        Ok(session)
    }

    /// Spawn a session that runs in the stage worktree (stage, contract or
    /// merge resolver).
    pub fn spawn_session(
        &self,
        kind: SessionType,
        stage: &Stage,
        worktree: &Worktree,
        session: Session,
        signal_path: &Path,
    ) -> Result<Session> {
        self.dispatch_spawn(session, |tmux, session| {
            tmux.spawn(kind, stage, session, signal_path, &worktree.path, true)
        })
    }

    /// Spawn a knowledge or adjudication session with a caller-selected
    /// working directory and no dedicated worktree.
    pub fn spawn_main_repo_session(
        &self,
        kind: SessionType,
        stage: &Stage,
        session: Session,
        signal_path: &Path,
        repo_root: &Path,
    ) -> Result<Session> {
        self.dispatch_spawn(session, |tmux, session| {
            tmux.spawn(kind, stage, session, signal_path, repo_root, false)
        })
    }

    /// Save history before teardown, since the server's scrollback ends with it.
    /// Saving never blocks the kill.
    pub fn kill_session(&self, session: &Session) -> Result<()> {
        save_history(&self.work_dir, session);

        // Capture PID identity before either teardown path can remove its
        // evidence. `session.pid` is never a destructive fallback.
        let process_was_verified_alive = launch::session_process_status(&self.work_dir, session)
            == launch::SessionProcessStatus::VerifiedAlive;

        // Ask the attributed tmux server to exit before signalling its pane.
        // Reversing these steps lets the last pane take the server down first,
        // after which `kill-server` reports failure against a socket that is
        // merely in the process of disappearing. Keep this result while still
        // attempting the guarded PID path below: a failed server kill retains
        // the socket and propagates, but need not leave a verified pane alive.
        let server_teardown = teardown_socket(&socket_name(session));
        if process_was_verified_alive {
            let _ = launch::pid_only_terminate(&self.work_dir, session);
        }
        server_teardown
    }

    /// Release what a session whose agent has already exited still holds.
    ///
    /// A tmux session's server outlives the agent (`remain-on-exit` keeps the
    /// dead pane so its history can be saved), so an exit nobody kills would
    /// leave the server running for good. This ends it through
    /// [`Self::kill_session`], which saves the history first, and tries again
    /// once when that fails.
    pub fn release_ended_session(&self, session: &Session) -> Result<()> {
        end_tmux_server(session, || self.kill_session(session))
    }

    /// Whether `session` is alive, using ONLY the PID layers — never
    /// `tmux has-session`.
    ///
    /// A server whose pane process has died but which has not yet reaped
    /// itself still answers `has-session` with exit 0. Using that as a
    /// liveness source would make the monitor report a dead claude as ALIVE,
    /// never file the crash, and never retry — defeating the containment
    /// property this backend exists to deliver. PID-file evidence (with
    /// start-time verification against reuse) is the only source of truth,
    /// which is precisely what `launch::pid_only_is_alive` implements; this
    /// lane simply adds NOTHING on top of it.
    pub fn is_session_alive(&self, session: &Session) -> Result<bool> {
        Ok(launch::pid_only_is_alive(&self.work_dir, session))
    }

    /// Whether `session` is gone, probing [`Self::is_session_alive`] until
    /// `timeout` elapses. A kill signals and returns at once, so an agent that
    /// is exiting as asked still answers the first probe. A probe error is
    /// uncertainty, not proof of death, and is returned.
    pub fn wait_session_gone(&self, session: &Session, timeout: Duration) -> Result<bool> {
        let deadline = Instant::now() + timeout;
        loop {
            if !self.is_session_alive(session)? {
                return Ok(true);
            }
            if Instant::now() >= deadline {
                return Ok(false);
            }
            std::thread::sleep(SESSION_GONE_POLL_INTERVAL);
        }
    }
}

/// Run `end_server` and, when it fails, once more: a `kill-server` that times
/// out under load usually succeeds on the next try. The caller records the
/// session as ended whatever happens here, so a server that survives both
/// attempts stays until `loom clean`; every failure names the session and the
/// socket, so that server can be found.
fn end_tmux_server(session: &Session, mut end_server: impl FnMut() -> Result<()>) -> Result<()> {
    let Err(first) = end_server() else {
        return Ok(());
    };
    let socket = socket_name(session);
    tracing::warn!(
        session_id = %session.id,
        %socket,
        error = %format!("{first:#}"),
        "Could not end the tmux server of an ended session; retrying once"
    );
    end_server().map_err(|second| {
        anyhow::anyhow!(
            "the tmux server on socket {socket} of ended session {} is still running \
             (`loom clean` ends it): {second:#}",
            session.id
        )
    })
}

#[cfg(test)]
#[path = "backend_tests.rs"]
mod tests;
