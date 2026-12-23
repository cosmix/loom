//! Contract for the `unit-claim` hook entry: the command line must register it,
//! so `loom hook unit-claim --help` prints that entry's own usage rather than
//! the parent hook's help or an unknown-subcommand error.

use std::process::{Command, Output};

/// Runs `loom hook unit-claim --help` from a fresh temporary directory with no
/// inherited `LOOM_*` variable and a shared, empty home.
fn unit_claim_help() -> Output {
    let home = tempfile::TempDir::new().expect("temp home");
    let mut command = Command::new(env!("CARGO_BIN_EXE_loom"));
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("LOOM_") {
            command.env_remove(key);
        }
    }
    command
        .args(["hook", "unit-claim", "--help"])
        .current_dir(home.path())
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path().join(".config"))
        .env("XDG_DATA_HOME", home.path().join(".local/share"))
        .env("XDG_STATE_HOME", home.path().join(".local/state"))
        .env("XDG_CACHE_HOME", home.path().join(".cache"))
        .env("NO_COLOR", "1")
        .output()
        .expect("run loom hook unit-claim --help")
}

#[test]
fn unit_claim_resolves() {
    let output = unit_claim_help();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert_eq!(
        output.status.code(),
        Some(0),
        "loom hook unit-claim --help must exit 0\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert!(
        stdout.contains("hook unit-claim"),
        "help must be the unit-claim entry's own usage line, not a parent's\n\
         stdout: {stdout}\nstderr: {stderr}"
    );
}
