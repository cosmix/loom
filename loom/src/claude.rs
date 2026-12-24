//! Shared Claude binary resolution and foreground-session driving.

use crate::process::sign_in::{SESSION_KEY_ENV, SIGN_IN_ENV_NAMES};
use anyhow::{bail, Result};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub mod auth;
pub(crate) mod idle;
#[cfg(test)]
mod key_contract_tests;
mod session;
pub(crate) use session::{
    classify_exit, remove_if_exists, ClaudeOutcome, ExitAction, AGENT_TEAMS_ENV,
};

/// Spawn `claude_path` with `args` in the foreground (inherited stdin/stdout/stderr,
/// `AGENT_TEAMS_ENV=1`, cwd = `cwd`), clear any stale `marker` first (creating its
/// parent dir), and return `Completed` once `marker` appears (after SIGTERM then
/// SIGKILL teardown). If the child has already exited, return `Completed` when the
/// marker exists and `Exited(status)` otherwise. Deletes the marker before returning.
///
/// A session that makes no progress (no transcript growth, no keystroke) for
/// `pressure.step_timeout_secs` is terminated and reported as an
/// [`idle::StepStalled`] error.
///
/// Defined here, not re-exported from `session`: the source graph does not follow
/// that re-export, and a plan's `reachable` checks walk the graph to this function.
pub(crate) fn run_foreground(
    claude_path: &Path,
    cwd: &Path,
    args: &[String],
    marker: &Path,
) -> Result<ClaudeOutcome> {
    let limit = crate::pressure::models::step_timeout_for(cwd);
    session::run_foreground_within(claude_path, cwd, args, marker, None, limit)
}

/// [`run_foreground`] with an environment of `env` and `AGENT_TEAMS_ENV=1`
/// alone: nothing is inherited, and no sign-in variable is added, so `env`
/// carries the ones the session signs in with.
pub(crate) fn run_foreground_isolated(
    claude_path: &Path,
    cwd: &Path,
    args: &[String],
    marker: &Path,
    env: &[(OsString, OsString)],
) -> Result<ClaudeOutcome> {
    let limit = crate::pressure::models::step_timeout_for(cwd);
    session::run_foreground_within(claude_path, cwd, args, marker, Some(env), limit)
}

/// Prefixes of the variables that configure how `claude` signs in and reaches
/// its provider: the Anthropic endpoint and models, the cloud providers, their
/// proxies' authentication (`CLAUDE_CODE_SKIP_*_AUTH`) and client certificates.
const PROVIDER_PREFIXES: [&str; 8] = [
    "ANTHROPIC_",
    "CLAUDE_CODE_USE_",
    "CLAUDE_CODE_SKIP_",
    "CLAUDE_CODE_CLIENT_",
    "AWS_",
    "GOOGLE_",
    "AZURE_",
    "VERTEX_REGION_",
];

/// Further variables of the same purpose, by exact name.
const PROVIDER_NAMES: [&str; 19] = [
    "CLOUD_ML_REGION",
    "CLOUDSDK_CONFIG",
    "GCLOUD_PROJECT",
    CONFIG_DIR_ENV,
    "NODE_EXTRA_CA_CERTS",
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
    "NODE_TLS_REJECT_UNAUTHORIZED",
    "NODE_USE_SYSTEM_CA",
    "CLAUDE_CODE_CERT_STORE",
    "CLAUDE_CODE_CUSTOM_OAUTH_URL",
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "NO_PROXY",
    "ALL_PROXY",
    "http_proxy",
    "https_proxy",
    "no_proxy",
    "all_proxy",
];

/// The provider variables the agent's commands may read as well: locations,
/// regions and TLS settings, besides `VERTEX_REGION_*`. Every other one is denied
/// to them, a proxy included, since its URL can hold a password.
const LOCATION_NAMES: [&str; 11] = [
    "CLOUD_ML_REGION",
    "CLOUDSDK_CONFIG",
    CONFIG_DIR_ENV,
    "NODE_EXTRA_CA_CERTS",
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
    "NODE_TLS_REJECT_UNAUTHORIZED",
    "NODE_USE_SYSTEM_CA",
    "CLAUDE_CODE_CERT_STORE",
    "AWS_REGION",
    "AWS_DEFAULT_REGION",
];

/// Moves the `~/.claude` directory `claude` keeps its login and settings in.
pub(crate) const CONFIG_DIR_ENV: &str = "CLAUDE_CONFIG_DIR";

/// The non-empty provider variables in `source`, without the sign-in ones:
/// `SignInEnv::session_pairs` decides which of those a session gets, and under
/// which name.
pub(crate) fn provider_environment(source: &[(OsString, OsString)]) -> Vec<(OsString, OsString)> {
    source
        .iter()
        .filter(|(name, value)| !value.is_empty() && name.to_str().is_some_and(is_provider))
        .cloned()
        .collect()
}

/// A name that is no plain identifier, such as an exported shell function's,
/// is never a provider variable: the deny list could not name it.
fn is_provider(name: &str) -> bool {
    let identifier = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    let signs_in = name == SESSION_KEY_ENV || SIGN_IN_ENV_NAMES.contains(&name);
    let listed = PROVIDER_NAMES.contains(&name)
        || PROVIDER_PREFIXES
            .iter()
            .any(|prefix| name.starts_with(prefix));
    identifier && !signs_in && listed
}

/// Whether the commands an agent runs may read the provider variable `name`.
pub(crate) fn commands_may_read(name: &str) -> bool {
    LOCATION_NAMES.contains(&name) || name.starts_with("VERTEX_REGION_")
}

/// Claude model aliases `loom pressure` accepts for its foreground steps,
/// cheapest tier first (mirrors loom-hooks/spawn-guard.sh's tier ranking). The
/// matching reasoning-effort value set is
/// `crate::models::stage::ALLOWED_REASONING_EFFORTS` — defined there because a
/// stage's own `reasoning_effort` field validates against it too, so there is
/// no separate `CLAUDE_EFFORTS` constant here.
pub const CLAUDE_MODELS: &[&str] = &["haiku", "sonnet", "opus", "fable"];

/// Claude model both pressure-run steps default to.
pub const DEFAULT_PRESSURE_CLAUDE_MODEL: &str = "opus";

/// Reasoning effort for the Claude pressure pass.
pub const DEFAULT_PRESSURE_CLAUDE_EFFORT: &str = "high";

/// Claude reasoning effort the `/address` reconciliation step defaults to:
/// reconciling a written report is cheaper work than producing it.
pub const DEFAULT_PRESSURE_ADDRESS_EFFORT: &str = "high";

/// Built-in number of pressure/address rounds `loom pressure` runs absent a
/// `--rounds` flag or a `pressure.rounds` setting.
pub const DEFAULT_PRESSURE_ROUNDS: u32 = 1;

/// Built-in number of seconds a step of `loom pressure`, `loom knowledge
/// bootstrap` or the planner's pressure run may show no progress before it is
/// stopped.
pub const DEFAULT_PRESSURE_STEP_TIMEOUT_SECS: u32 = 1800;

/// Built-in model the `loom-code-reviewer` subagent runs on absent a
/// `models.code_reviewer_model` setting.
pub const DEFAULT_CODE_REVIEWER_MODEL: &str = "opus";

/// Reasoning effort for a code review without an override.
pub const DEFAULT_CODE_REVIEWER_EFFORT: &str = "high";

/// Model for contract writing without an override.
pub const DEFAULT_CONTRACT_WRITER_MODEL: &str = "opus";

/// Reasoning effort for contract writing without an override.
pub const DEFAULT_CONTRACT_WRITER_EFFORT: &str = "high";

pub const DEFAULT_ADJUDICATION_MODEL: &str = "opus";
pub const DEFAULT_ADJUDICATION_EFFORT: &str = "high";
pub const DEFAULT_ADJUDICATION_EDIT_MODEL: &str = "sonnet";
pub const DEFAULT_ADJUDICATION_EDIT_EFFORT: &str = "medium";
pub const DEFAULT_MERGE_MODEL: &str = "sonnet";
pub const DEFAULT_MERGE_EFFORT: &str = "medium";

/// Find the absolute path to the claude binary
///
/// On macOS, spawned terminals don't inherit the parent's PATH, so we need
/// to resolve claude's path at script generation time.
pub fn find_claude_path() -> Result<PathBuf> {
    #[cfg(test)]
    if let Some(path) = test_override::get() {
        return Ok(path);
    }
    // First try which::which (uses current PATH)
    if let Ok(path) = which::which("claude") {
        return Ok(path);
    }

    // Common installation locations
    // Note: ~/.claude/local/claude is the official Claude Code install location
    let candidates = [
        dirs::home_dir().map(|h| h.join(".claude/local/claude")),
        dirs::home_dir().map(|h| h.join(".local/bin/claude")),
        dirs::home_dir().map(|h| h.join(".cargo/bin/claude")),
        Some(PathBuf::from("/usr/local/bin/claude")),
        Some(PathBuf::from("/opt/homebrew/bin/claude")),
    ];

    for candidate in candidates.into_iter().flatten() {
        if candidate.exists() {
            return Ok(candidate);
        }
    }

    bail!("claude binary not found in PATH or common locations. Checked: ~/.claude/local/claude, ~/.local/bin/claude, /usr/local/bin/claude")
}

/// A test's stand-in for the claude binary, so a test resolves its stub
/// without rewriting the process-wide `PATH`.
#[cfg(test)]
pub(crate) mod test_override {
    use std::cell::RefCell;
    use std::path::PathBuf;

    thread_local! {
        static CLAUDE: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    }

    pub(super) fn get() -> Option<PathBuf> {
        CLAUDE.with(|slot| slot.borrow().clone())
    }

    /// Makes [`super::find_claude_path`] answer `path` on THIS thread until
    /// dropped; other threads' tests keep resolving from the real `PATH`. Only
    /// code the test runs on its own thread sees it.
    #[must_use = "the override ends when the guard drops"]
    pub(crate) struct Guard(Option<PathBuf>);

    impl Guard {
        pub(crate) fn set(path: PathBuf) -> Self {
            Self(CLAUDE.with(|slot| slot.borrow_mut().replace(path)))
        }
    }

    impl Drop for Guard {
        fn drop(&mut self) {
            CLAUDE.with(|slot| *slot.borrow_mut() = self.0.take());
        }
    }
}
