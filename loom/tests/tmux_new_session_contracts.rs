//! Contracts for the tmux spawn rule: a spawn succeeds exactly when
//! `new-session` exits 0 and `has-session` on the same socket finds the
//! session. Stderr never decides on its own; it is carried into the error when
//! the probe fails. A stub `tmux` first on PATH stands in for the server, so no
//! tmux server runs.

use serial_test::serial;
use std::ffi::OsString;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

use loom::orchestrator::terminal::tmux::spawn_in_tmux;

/// A stub `tmux` first on PATH for the life of the guard. Every call appends
/// its arguments to `log`.
struct StubTmux {
    dir: TempDir,
    original: Option<OsString>,
}

impl StubTmux {
    /// `new_session` and `has_session` are the shell bodies run for those
    /// subcommands; every other call (`set-option`) exits 0.
    fn install(new_session: &str, has_session: &str) -> Self {
        let dir = TempDir::new().unwrap();
        let log = dir.path().join("calls.log");
        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\nfor arg in \"$@\"; do\n  case \"$arg\" in\n    \
             new-session) {new_session} ;;\n    has-session) {has_session} ;;\n  esac\ndone\nexit 0\n",
            log.display()
        );
        let stub = dir.path().join("tmux");
        std::fs::write(&stub, script).unwrap();
        std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).unwrap();
        let original = std::env::var_os("PATH");
        let mut entries = vec![dir.path().to_path_buf()];
        if let Some(path) = original.as_ref() {
            entries.extend(std::env::split_paths(path));
        }
        std::env::set_var("PATH", std::env::join_paths(entries).unwrap());
        Self { dir, original }
    }

    fn calls(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("calls.log")).unwrap_or_default()
    }

    fn workdir(&self) -> PathBuf {
        self.dir.path().to_path_buf()
    }
}

impl Drop for StubTmux {
    fn drop(&mut self) {
        match &self.original {
            Some(value) => std::env::set_var("PATH", value),
            None => std::env::remove_var("PATH"),
        }
    }
}

#[test]
#[serial]
fn exit_zero_stderr_warning_with_session_is_ok() {
    let stub = StubTmux::install(
        "echo '/home/user/.tmux.conf:3: unknown option: mouse-mode' >&2; exit 0",
        "exit 0",
    );

    let spawned = spawn_in_tmux(
        "loom-contract-warning",
        "stage-session",
        &stub.workdir(),
        Path::new("/bin/sh"),
    );

    let calls = stub.calls();
    assert!(
        calls.contains("new-session"),
        "the stub tmux must be the one run: {calls}"
    );
    assert!(
        spawned.is_ok(),
        "a config warning on a session that exists must not fail the spawn: {:#}",
        spawned.unwrap_err()
    );
}

#[test]
#[serial]
fn exit_zero_creation_failure_without_session_is_refused_with_stderr() {
    let stub = StubTmux::install(
        "echo 'error creating /tmp/tmux-501/loom-contract-lost (Operation not permitted)' >&2; exit 0",
        "echo 'no server running on /tmp/tmux-501/loom-contract-lost' >&2; exit 1",
    );

    let spawned = spawn_in_tmux(
        "loom-contract-lost",
        "stage-session",
        &stub.workdir(),
        Path::new("/bin/sh"),
    );

    let calls = stub.calls();
    let error = spawned.expect_err("a lost server must not be reported as a spawn");
    let text = format!("{error:#}");
    assert!(
        calls.contains("has-session"),
        "the has-session probe must decide: {calls}"
    );
    assert!(
        text.contains("has-session failed"),
        "the error must come from the probe: {text}"
    );
    assert!(
        text.contains("Operation not permitted"),
        "the error must carry what new-session said: {text}"
    );
}
