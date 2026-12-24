//! Login probe for the claude CLI: `claude auth status --json`.
//!
//! Stage sessions run under the minimal environment of
//! [`crate::process::agent_session_environment_from`], not the daemon's, so the
//! probe that matters runs the CLI under that same environment
//! ([`stage_auth_status`]), plus the sign-in variables such a session is given
//! ([`session_sign_in`]). The CLI's JSON carries identity (`email`, `orgId`,
//! `orgName`); nothing here reads, stores, or prints those fields.

use crate::process::sign_in::{self, SignInEnv};
use crate::process::{agent_session_environment_from, run_bounded, BoundedOutput};
use std::ffi::OsString;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::Duration;

/// Wall-clock bound on one `claude auth status` run.
const PROBE_TIMEOUT: Duration = Duration::from_secs(30);

/// What `claude auth status --json` says about the login.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthProbe {
    /// The CLI is logged in; `method` is its `authMethod` (for example `claude.ai`).
    LoggedIn { method: String },
    /// The CLI reports it is not logged in.
    NotLoggedIn,
    /// The probe could not tell; the text is a fixed reason, never CLI output.
    Unknown(String),
}

/// Interpret the stdout of `claude auth status --json`.
///
/// Only `loggedIn` and `authMethod` are read. A logged-out status is
/// `NotLoggedIn` whatever the exit status (the CLI exits 1 for it); output that
/// does not parse, or lacks `loggedIn`, is `Unknown` whatever the exit status.
pub fn parse_auth_status(stdout: &str, exit_success: bool) -> AuthProbe {
    let value: serde_json::Value = match serde_json::from_str(stdout) {
        Ok(value) => value,
        // serde_json's Display carries a line and column, never the input.
        Err(error) => return AuthProbe::Unknown(format!("unparseable auth status: {error}")),
    };
    match value.get("loggedIn").and_then(serde_json::Value::as_bool) {
        Some(true) => AuthProbe::LoggedIn {
            method: value
                .get("authMethod")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("unknown")
                .to_string(),
        },
        Some(false) => AuthProbe::NotLoggedIn,
        None => AuthProbe::Unknown(format!(
            "auth status has no loggedIn field (exit success: {exit_success})"
        )),
    }
}

/// Run `claude auth status --json` with `sign_in` added to the environment. `env`
/// of `Some` replaces the environment with exactly those pairs first; `None`
/// inherits the caller's.
fn run_auth_status(
    claude_path: &Path,
    env: Option<Vec<(OsString, OsString)>>,
    sign_in: &SignInEnv,
) -> AuthProbe {
    let mut command = Command::new(claude_path);
    command
        .args(["auth", "status", "--json"])
        .stdin(Stdio::null());
    if let Some(env) = env {
        command.env_clear().envs(env);
    }
    sign_in.apply_to(&mut command);
    match run_bounded(&mut command, PROBE_TIMEOUT) {
        Ok(BoundedOutput::Completed(output)) => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            parse_auth_status(&stdout, output.status.success())
        }
        Ok(BoundedOutput::TimedOut) => {
            AuthProbe::Unknown(format!("timed out after {}s", PROBE_TIMEOUT.as_secs()))
        }
        Err(error) => {
            let kind = error
                .chain()
                .find_map(|cause| cause.downcast_ref::<std::io::Error>())
                .map(|io| format!("{:?}", io.kind()));
            AuthProbe::Unknown(match kind {
                Some(kind) => format!("could not run claude: {kind}"),
                None => "could not run claude".to_string(),
            })
        }
    }
}

/// The login verdict under the environment stage sessions receive.
pub fn stage_auth_status(claude_path: &Path) -> AuthProbe {
    stage_auth_status_from(
        claude_path,
        with_sign_in(std::env::vars_os(), &session_sign_in()),
    )
}

/// `host` followed by the variables of `sign_in`. `main` takes them out of the
/// process environment, so `host` alone reads as signed out for a key user.
fn with_sign_in(
    host: impl IntoIterator<Item = (OsString, OsString)>,
    sign_in: &SignInEnv,
) -> impl Iterator<Item = (OsString, OsString)> {
    let sign_in = sign_in.pairs().into_iter();
    host.into_iter()
        .chain(sign_in.map(|(name, value)| (name.into(), value)))
}

/// [`stage_auth_status`] over an explicit environment source, which includes
/// the sign-in variables.
pub(crate) fn stage_auth_status_from<I, K, V>(claude_path: &Path, source: I) -> AuthProbe
where
    I: IntoIterator<Item = (K, V)>,
    K: Into<OsString>,
    V: Into<OsString>,
{
    let source: Vec<(OsString, OsString)> = source
        .into_iter()
        .map(|(name, value)| (name.into(), value.into()))
        .collect();
    let sign_in = SignInEnv::from_source(source.iter().cloned());
    let env = agent_session_environment_from(source);
    run_auth_status(claude_path, Some(env), &sign_in)
}

/// The sign-in variables an unattended or loom-configured session gets.
///
/// A login that works without them wins: handing such a session the key would
/// move it to API billing unasked. The login is probed at most once per process,
/// and not at all when no variable is held.
///
/// The verdict, an inconclusive one included, lasts the whole process, so the
/// settings and the environment of a session always agree. A long-lived daemon
/// needs a new `loom run` after the login changes.
pub fn session_sign_in() -> SignInEnv {
    static SESSION: OnceLock<SignInEnv> = OnceLock::new();
    SESSION
        .get_or_init(|| session_sign_in_from(sign_in::current(), || probe_without_sign_in(None)))
        .clone()
}

/// [`session_sign_in`] for a session whose CLI keeps its login in `config_dir`.
/// `None` is the default directory.
pub(crate) fn sign_in_for_config_dir(config_dir: Option<&Path>) -> SignInEnv {
    match config_dir {
        None => session_sign_in(),
        Some(dir) => session_sign_in_from(sign_in::current(), || probe_without_sign_in(Some(dir))),
    }
}

/// The login verdict under the stage environment without any sign-in variable.
fn probe_without_sign_in(config_dir: Option<&Path>) -> AuthProbe {
    match super::find_claude_path() {
        Ok(path) => run_auth_status(
            &path,
            Some(probe_environment(std::env::vars_os(), config_dir)),
            &SignInEnv::default(),
        ),
        Err(_) => AuthProbe::Unknown("claude binary not found".to_string()),
    }
}

/// The stage environment over `source`, plus `CLAUDE_CONFIG_DIR` for a
/// `config_dir`: the login is looked for where the session will look.
fn probe_environment(
    source: impl IntoIterator<Item = (OsString, OsString)>,
    config_dir: Option<&Path>,
) -> Vec<(OsString, OsString)> {
    let mut env = agent_session_environment_from(source);
    if let Some(dir) = config_dir {
        env.push((super::CONFIG_DIR_ENV.into(), dir.into()));
    }
    env
}

/// [`session_sign_in`] for the variables `held`, with `probe` telling whether
/// the CLI is logged in without them. An inconclusive probe keeps them, so a
/// slow one cannot sign out a user who has only a key.
fn session_sign_in_from(held: SignInEnv, probe: impl FnOnce() -> AuthProbe) -> SignInEnv {
    if held.is_empty() {
        return held;
    }
    match probe() {
        AuthProbe::LoggedIn { .. } => SignInEnv::default(),
        AuthProbe::NotLoggedIn => held,
        AuthProbe::Unknown(reason) => {
            tracing::warn!(
                "cannot tell whether claude is logged in without the sign-in variables \
                 ({reason}); sessions get them"
            );
            held
        }
    }
}

/// The login verdict under the operator's own environment, with the sign-in
/// variables loom was started with. It tells a logged-out CLI apart from one
/// that only the stage environment cannot see.
pub fn operator_auth_status(claude_path: &Path) -> AuthProbe {
    run_auth_status(claude_path, None, &sign_in::current())
}

#[cfg(test)]
#[path = "auth_tests.rs"]
mod tests;
