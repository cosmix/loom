//! Detect prerequisites that make the planning server read-only.

use crate::claude::auth::{stage_auth_status, AuthProbe};

use super::hosted::oplog::{self, OpEvent};
use super::lifecycle;
use super::wire::server::{MissingPrereq, PrereqKind};

#[derive(Clone, Debug)]
pub struct ReadOnly {
    problems: Vec<MissingPrereq>,
}

impl ReadOnly {
    /// Probe the host. `sandbox` is `plan.sandbox`: with it off, bubblewrap and socat are not
    /// needed, so their absence does not make the server read-only.
    pub fn detect(sandbox: bool) -> Self {
        let tmux = which::which("tmux").is_ok();
        let claude = crate::claude::find_claude_path()
            .ok()
            .map(|path| stage_auth_status(&path));
        let sandbox = sandbox_problem(sandbox, host_sandbox_problem);
        Self::from_problems(collect_problems(tmux, claude, sandbox))
    }

    pub fn from_problems(problems: Vec<MissingPrereq>) -> Self {
        Self { problems }
    }

    pub fn is_read_only(&self) -> bool {
        !self.problems.is_empty()
    }

    pub fn problems(&self) -> &[MissingPrereq] {
        &self.problems
    }
}

pub fn emit_hosted_warnings(problems: &[MissingPrereq]) {
    for event in hosted_warnings(problems) {
        oplog::emit(&event);
    }
}

pub(super) fn hosted_warnings(problems: &[MissingPrereq]) -> Vec<OpEvent> {
    problems
        .iter()
        .map(|problem| {
            // Bound each field separately so a long diagnostic cannot cut off the fix.
            let message = lifecycle::safe(&problem.message);
            let fix = lifecycle::safe(&problem.fix);
            OpEvent::Warning {
                message: format!("{}. {fix}", message.trim_end_matches('.')),
            }
        })
        .collect()
}

/// The sandbox prerequisite problem `probe` finds; none when the sandbox is off.
pub(super) fn sandbox_problem(
    enabled: bool,
    probe: impl FnOnce() -> Option<String>,
) -> Option<String> {
    if enabled {
        probe()
    } else {
        None
    }
}

#[cfg(target_os = "linux")]
fn host_sandbox_problem() -> Option<String> {
    let version = std::fs::read_to_string("/proc/version").ok();
    crate::sandbox::prerequisites::sandbox_prerequisite_problem(
        version.as_deref(),
        which::which("bwrap").is_ok(),
        which::which("socat").is_ok(),
    )
}

#[cfg(not(target_os = "linux"))]
fn host_sandbox_problem() -> Option<String> {
    None
}

fn problem(what: PrereqKind, message: impl Into<String>, fix: &str) -> MissingPrereq {
    MissingPrereq {
        what,
        message: message.into(),
        fix: fix.to_string(),
    }
}

pub(super) fn collect_problems(
    tmux: bool,
    claude: Option<AuthProbe>,
    sandbox: Option<String>,
) -> Vec<MissingPrereq> {
    let mut problems = Vec::new();
    if !tmux {
        problems.push(problem(
            PrereqKind::Tmux,
            "tmux is not on PATH",
            "Install tmux",
        ));
    }
    match claude {
        None => problems.push(problem(
            PrereqKind::Claude,
            "claude is not on PATH",
            "Install Claude Code",
        )),
        Some(AuthProbe::NotLoggedIn) => problems.push(problem(
            PrereqKind::ClaudeLogin,
            "Claude Code is not logged in",
            "Run claude auth login, or set ANTHROPIC_API_KEY",
        )),
        Some(AuthProbe::Unknown(reason)) => problems.push(problem(
            PrereqKind::ClaudeLogin,
            format!("could not determine the Claude Code login ({reason})"),
            "Run claude auth login",
        )),
        Some(AuthProbe::LoggedIn { .. }) => {}
    }
    if let Some(message) = sandbox {
        problems.push(problem(
            PrereqKind::Sandbox,
            message,
            "Install bubblewrap and socat",
        ));
    }
    problems
}
