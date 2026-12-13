use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::confirm_session;

fn write_tmux_stub(dir: &Path, probe_body: &str) -> PathBuf {
    let program = dir.join("tmux");
    let script =
        format!("#!/bin/sh\nprintf '%s\\n' \"$@\" >> \"${{0%/*}}/calls.log\"\n{probe_body}\n");
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    program
}

#[test]
fn confirmed_session_accepts_a_config_warning() {
    let dir = TempDir::new().unwrap();
    let program = write_tmux_stub(dir.path(), "exit 0");

    confirm_session(
        program.as_os_str(),
        "loom-socket",
        "stage-session",
        true,
        "~/.tmux.conf: unknown option: mouse-mode\n",
    )
    .unwrap();

    let calls = fs::read_to_string(dir.path().join("calls.log")).unwrap();
    assert_eq!(calls, "-L\nloom-socket\nhas-session\n-t\n=stage-session\n");
}

#[test]
fn missing_session_error_preserves_startup_diagnostics() {
    let dir = TempDir::new().unwrap();
    let program = write_tmux_stub(dir.path(), "echo 'no server running' >&2; exit 1");

    let err = confirm_session(
        program.as_os_str(),
        "loom-socket",
        "stage-session",
        true,
        "error creating <path> (Operation not permitted)\n",
    )
    .expect_err("a failed probe must fail the spawn");

    assert_eq!(
        err.to_string(),
        "tmux has-session failed for 'stage-session' on socket 'loom-socket': no server running \
         (new-session said: error creating <path> (Operation not permitted))"
    );
}

#[test]
fn failed_new_session_skips_the_probe() {
    let dir = TempDir::new().unwrap();
    let program = write_tmux_stub(dir.path(), "exit 0");

    let err = confirm_session(
        program.as_os_str(),
        "loom-socket",
        "stage-session",
        false,
        "Permission denied",
    )
    .expect_err("a non-zero new-session exit must fail the spawn");

    assert_eq!(
        err.to_string(),
        "tmux new-session failed for socket 'loom-socket': Permission denied"
    );
    assert!(!dir.path().join("calls.log").try_exists().unwrap());
}
