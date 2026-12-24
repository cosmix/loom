//! Minimal environment inherited by the long-lived daemon process.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::fs::work_dir::WorkDir;
use crate::git::signing::SIGNING_ENV_NAMES;
use crate::sandbox::settings::policy::refused_homes;

const HOST_ENV_ALLOWLIST: &[&str] = &[
    "HOME",
    "PATH",
    "USER",
    "LOGNAME",
    "SHELL",
    "LANG",
    "LANGUAGE",
    "TERM",
    // TERMINFO/TERMINFO_DIRS locations, paired with TERM above — together
    // with HOME (already forwarded, which covers `~/.terminfo`) these are the
    // standard ncurses resolution inputs. TERM only names the terminal;
    // these say where its capability database lives, and forwarding the name
    // without the database forwards half a contract: any terminal whose
    // terminfo entry is not bundled into the system database (kitty is the
    // observed instance) leaves TERM unresolvable for anything spawned under
    // this environment, which is how a terminal-database problem can read as
    // "the server is not accepting clients".
    "TERMINFO",
    "TERMINFO_DIRS",
    "COLORTERM",
    "TERM_PROGRAM",
    "TERM_PROGRAM_VERSION",
    "DISPLAY",
    "WAYLAND_DISPLAY",
    "XAUTHORITY",
    "DBUS_SESSION_BUS_ADDRESS",
    "XDG_RUNTIME_DIR",
    "TMUX",
    "TMUX_PANE",
    "TMUX_TMPDIR",
    "SSH_TTY",
    "TMPDIR",
    "TMP",
    "TEMP",
    // The quota poller is the daemon's first outbound HTTP caller (it polls
    // the claude.ai usage endpoint); without these a proxied network cannot
    // be reached from inside the daemon's stripped environment.
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "NO_PROXY",
    // Read by the daemon itself: `RUST_LOG` sets its tracing filter,
    // `LOOM_SCCACHE`, `RUSTC_WRAPPER` and the two `SCCACHE_*` names feed the
    // stage build cache (`orchestrator/terminal/launch/build_cache.rs`), and
    // `LOOM_HOME` locates the user config (`user_config`).
    "RUST_LOG",
    "SCCACHE_DIR",
    "SCCACHE_CACHE_SIZE",
    "LOOM_SCCACHE",
    "RUSTC_WRAPPER",
    "LOOM_HOME",
    // Where git reads the user's configuration. Locations, not credentials:
    // without them the daemon could read another global config than the
    // operator, and so another `commit.gpgsign`.
    "XDG_CONFIG_HOME",
    "GIT_CONFIG_GLOBAL",
    // Where the host's build caches live, read by the stage cache as
    // read-only seeds (`stage_cache::host_env_from_process`); `XDG_CACHE_HOME`
    // also places the stage cache root, so the daemon and the CLI resolve the
    // same one. `GOPROXY` and `GOFLAGS` are forwarded too; the capture
    // drops a `GOPROXY` with URL userinfo. `MAVEN_OPTS` stays out: it can
    // carry proxy passwords. The locations its tool modules read are added by
    // `is_allowed` (`stage_cache::tool_host_names`).
    "GOPATH",
    "GOMODCACHE",
    "CCACHE_DIR",
    "GRADLE_USER_HOME",
    "XDG_CACHE_HOME",
    "GOPROXY",
    "GOFLAGS",
    // The Rust tool homes, whose caches sessions are granted
    // (`sandbox::package_caches`). [`DaemonEnvironment::capture`] drops a value
    // loom refuses to grant.
    "CARGO_HOME",
    "RUSTUP_HOME",
];

const LOOM_CONTROL_ALLOWLIST: &[&str] = &["LOOM_HOOKS_DIR"];

/// Snapshot of the small host environment the daemon child is started with.
pub(super) struct DaemonEnvironment {
    variables: Vec<(OsString, OsString)>,
}

impl DaemonEnvironment {
    /// The daemon hands its tool homes to criteria and workers, which may read all
    /// of a `RUSTUP_HOME`, so a home refused for sessions never enters it: every
    /// process it starts uses the default home instead.
    pub(super) fn capture() -> Self {
        let (environment, refused) = Self::capture_accepted();
        for variable in refused {
            eprintln!(
                "Warning: ignoring {variable}: loom keeps no tool home in the directory it names"
            );
        }
        environment
    }

    /// The captured environment and the names of the tool home variables left out.
    fn capture_accepted() -> (Self, Vec<&'static str>) {
        let mut environment = Self::capture_from(std::env::vars_os());
        let refused = environment.drop_refused_homes(
            dirs::home_dir().as_deref(),
            &project_root(),
            crate::relay::scratch_root_from_env().ok().as_deref(),
        );
        (environment, refused)
    }

    /// Drop each tool home variable `refused_homes` names, or every one when
    /// `home` or `scratch_root` is unknown, and return the dropped names.
    fn drop_refused_homes(
        &mut self,
        home: Option<&Path>,
        repo_root: &Path,
        scratch_root: Option<&Path>,
    ) -> Vec<&'static str> {
        let value = |name: &str| {
            let (_, value) = self.variables.iter().find(|(key, _)| key == name)?;
            Some(value.clone())
        };
        let refused = refused_homes(value, home, repo_root, scratch_root);
        self.variables
            .retain(|(key, _)| !refused.iter().any(|name| key == name));
        refused
    }

    /// Start `command` from an empty environment holding only the captured
    /// allowlist, so neither the daemon nor any stage process it starts can
    /// observe the ambient secrets of the shell that ran `loom run`.
    pub(super) fn apply_to(&self, command: &mut Command) {
        command.env_clear().envs(
            self.variables
                .iter()
                .map(|(key, value)| (key.as_os_str(), value.as_os_str())),
        );
    }

    pub(super) fn capture_from<I, K, V>(source: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<OsString>,
        V: Into<OsString>,
    {
        let variables = source
            .into_iter()
            .map(|(key, value)| (key.into(), value.into()))
            .filter(|(key, value)| is_allowed(key) && !is_credential_proxy(key, value))
            .collect();
        Self { variables }
    }
}

/// A `GOPROXY` carrying URL userinfo is a credential: it never enters the
/// daemon's environment.
fn is_credential_proxy(key: &OsString, value: &OsString) -> bool {
    key == "GOPROXY" && crate::stage_cache::goproxy_has_userinfo(value)
}

/// The allowlisted subset of this process's environment: exactly what the
/// daemon child is started with.
pub(crate) fn daemon_environment_pairs() -> Vec<(OsString, OsString)> {
    DaemonEnvironment::capture_accepted().0.variables
}

/// The project `loom run` starts the daemon for, which inherits this directory.
fn project_root() -> PathBuf {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    WorkDir::new(&cwd)
        .ok()
        .and_then(|work_dir| work_dir.main_project_root())
        .unwrap_or(cwd)
}

/// A variable the daemon child receives. The signing variables reach the
/// daemon child only: it removes them from its own environment at startup
/// (`crate::git::signing::take_from_process`), so no stage process sees them.
fn is_allowed(key: &OsStr) -> bool {
    HOST_ENV_ALLOWLIST
        .iter()
        .chain(LOOM_CONTROL_ALLOWLIST)
        .chain(&SIGNING_ENV_NAMES)
        .copied()
        .chain(crate::stage_cache::tool_host_names())
        .any(|allowed| key == OsStr::new(allowed))
        || key.as_encoded_bytes().starts_with(b"LC_")
}

#[cfg(test)]
#[path = "environment_tests.rs"]
mod tests;
