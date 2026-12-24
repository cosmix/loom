//! The variables that sign `claude` in from the environment.
//!
//! Signing in with an API key or a token in the environment is a supported
//! mode, and no process but `claude` may see those variables. `main` takes them
//! out of loom's own environment before any thread exists
//! ([`take_from_process`]), so a build script, a git call or an acceptance
//! criterion cannot inherit them, and each start of `claude` adds them back.
//!
//! The standard library's `Debug` for `Command` prints its environment: never
//! format a command that carries these variables with `{:?}`.

use std::ffi::OsString;
use std::fmt;
use std::process::Command;
use std::sync::OnceLock;

const API_KEY: &str = "ANTHROPIC_API_KEY";
const BASE_URL: &str = "ANTHROPIC_BASE_URL";

/// The variables `claude` reads to sign in and to reach its endpoint.
pub const SIGN_IN_ENV_NAMES: [&str; 5] = [
    API_KEY,
    "ANTHROPIC_AUTH_TOKEN",
    "CLAUDE_CODE_OAUTH_TOKEN",
    BASE_URL,
    "ANTHROPIC_CUSTOM_HEADERS",
];

/// The name an unattended session holds the API key under. An interactive
/// `claude` that finds a new `ANTHROPIC_API_KEY` stops at a question about it; a
/// key its `apiKeyHelper` prints from this variable raises none.
pub const SESSION_KEY_ENV: &str = "LOOM_CLAUDE_API_KEY";

/// The `apiKeyHelper` command that prints the key held in [`SESSION_KEY_ENV`].
const API_KEY_HELPER: &str = r#"printf %s "$LOOM_CLAUDE_API_KEY""#;

/// The sign-in variables one environment holds, in [`SIGN_IN_ENV_NAMES`] order.
/// `Debug` prints their names only.
#[derive(Clone, Default)]
pub struct SignInEnv {
    held: Vec<(&'static str, OsString)>,
}

impl fmt::Debug for SignInEnv {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SignInEnv ")?;
        f.debug_list()
            .entries(self.held.iter().map(|(name, _)| name))
            .finish()
    }
}

impl SignInEnv {
    /// The sign-in variables in `source`. An empty value is not held, and the
    /// last of two values for one name wins. [`SESSION_KEY_ENV`] stands in for
    /// an absent `ANTHROPIC_API_KEY`, so a loom started inside a session still
    /// has the key.
    pub fn from_source<I, K, V>(source: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<OsString>,
        V: Into<OsString>,
    {
        let mut values: [Option<OsString>; SIGN_IN_ENV_NAMES.len()] = Default::default();
        let mut session_key = None;
        for (name, value) in source {
            let (name, value) = (name.into(), value.into());
            let value = (!value.is_empty()).then_some(value);
            if name == SESSION_KEY_ENV {
                session_key = value;
            } else if let Some(index) = SIGN_IN_ENV_NAMES.iter().position(|known| name == *known) {
                values[index] = value;
            }
        }
        let held = SIGN_IN_ENV_NAMES
            .into_iter()
            .zip(values)
            .filter_map(|(name, value)| {
                let value = if name == API_KEY {
                    value.or_else(|| session_key.take())
                } else {
                    value
                };
                value.map(|value| (name, value))
            })
            .collect();
        Self { held }
    }

    /// The held variables under the names `claude` reads. For a `claude` the
    /// operator sits in front of, or one that is not interactive.
    pub fn pairs(&self) -> Vec<(&'static str, OsString)> {
        self.held.clone()
    }

    /// [`Self::pairs`] for an unattended or loom-configured session: the API key
    /// is under [`SESSION_KEY_ENV`], for [`Self::api_key_helper`] to print.
    pub fn session_pairs(&self) -> Vec<(&'static str, OsString)> {
        self.held
            .iter()
            .map(|(name, value)| {
                let name = if *name == API_KEY {
                    SESSION_KEY_ENV
                } else {
                    name
                };
                (name, value.clone())
            })
            .collect()
    }

    /// Whether no sign-in variable is held.
    pub fn is_empty(&self) -> bool {
        self.held.is_empty()
    }

    /// Set the held variables on `command`, which must start `claude` or a loom
    /// process. Call it after any `env_clear`.
    pub fn apply_to(&self, command: &mut Command) {
        command.envs(self.held.iter().map(|(name, value)| (name, value)));
    }

    /// The `apiKeyHelper` setting a session given [`Self::session_pairs`] needs;
    /// `None` when no API key is held.
    pub fn api_key_helper(&self) -> Option<&'static str> {
        self.held
            .iter()
            .any(|(name, _)| *name == API_KEY)
            .then_some(API_KEY_HELPER)
    }
}

static INSTALLED: OnceLock<SignInEnv> = OnceLock::new();

/// Capture the sign-in variables for this process, then remove them from its
/// environment. A second call keeps the first capture. Call it before any
/// thread exists: changing the environment races every thread that reads it.
pub fn take_from_process() {
    let _already_installed = INSTALLED.set(SignInEnv::from_source(std::env::vars_os()));
    for name in SIGN_IN_ENV_NAMES.into_iter().chain([SESSION_KEY_ENV]) {
        std::env::remove_var(name);
    }
}

/// The variables [`take_from_process`] captured, else what the process
/// environment holds now. In loom's unit tests that fallback is empty, so no
/// test depends on the shell it runs from.
pub fn current() -> SignInEnv {
    match INSTALLED.get() {
        Some(installed) => installed.clone(),
        None if cfg!(test) => SignInEnv::default(),
        None => SignInEnv::from_source(std::env::vars_os()),
    }
}

/// Set the variables of [`current`] on `command`: see [`SignInEnv::apply_to`].
pub fn apply(command: &mut Command) {
    current().apply_to(command);
}

/// The `sandbox.credentials` settings that keep every secret sign-in variable
/// from the commands an agent runs. `ANTHROPIC_BASE_URL` is a location.
pub fn credential_denies() -> serde_json::Value {
    let denies: Vec<serde_json::Value> = SIGN_IN_ENV_NAMES
        .into_iter()
        .filter(|name| *name != BASE_URL)
        .chain([SESSION_KEY_ENV])
        .map(|name| serde_json::json!({ "name": name, "mode": "deny" }))
        .collect();
    serde_json::json!({ "envVars": denies })
}

#[cfg(test)]
#[path = "sign_in_tests.rs"]
mod tests;
