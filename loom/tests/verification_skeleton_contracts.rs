//! Contract `loom-test-and-stats-export-resolve`: `loom test` and
//! `loom stats export` are on the command tree with their flags, and a missing
//! required argument fails at clap's parse stage, never inside a stub body.

use std::process::{Command, Output, Stdio};

use tempfile::TempDir;

/// The built binary, run with a cleared environment in an empty directory, so
/// no live loom state of the session running this test can be reached.
fn loom(args: &[&str]) -> Output {
    let home = TempDir::new().expect("create a scratch HOME");
    Command::new(env!("CARGO_BIN_EXE_loom"))
        .args(args)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", home.path())
        .current_dir(home.path())
        .stdin(Stdio::null())
        .output()
        .expect("run the loom binary")
}

/// Asserts that `loom <args>` exits 0 and its help lists `flag`.
fn assert_help_lists_flag(args: &[&str], flag: &str) {
    let command = args.join(" ");
    let run = loom(args);
    let code = run.status.code();
    let stdout = String::from_utf8_lossy(&run.stdout);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(
        run.status.success(),
        "`loom {command}` must exit 0: exit {code:?}, stderr: {stderr}"
    );
    assert!(
        stdout.contains(flag),
        "`loom {command}` help must list `{flag}`: exit {code:?}, stdout: {stdout}, \
         stderr: {stderr}"
    );
}

/// Asserts that `loom <args>` fails at clap's parse stage: exit 2, the
/// "required arguments were not provided" error, and an error naming `missing`.
/// A stub reached by parsing would panic or print its "replaced by stage"
/// message, so both are rejected.
fn assert_missing_argument_fails_at_parse(args: &[&str], missing: &str) {
    let command = args.join(" ");
    let run = loom(args);
    let code = run.status.code();
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(
        code == Some(2),
        "`loom {command}` must fail at parse with exit 2: got exit {code:?}, stderr: {stderr}"
    );
    assert!(
        stderr.contains("required arguments were not provided"),
        "`loom {command}` must fail with \"required arguments were not provided\" \
         (an unknown subcommand is not enough): exit {code:?}, stderr: {stderr}"
    );
    assert!(
        stderr.to_lowercase().contains(&missing.to_lowercase()),
        "`loom {command}` must name `{missing}` in its parse error: exit {code:?}, \
         stderr: {stderr}"
    );
    assert!(
        !stderr.contains("panicked") && !stderr.contains("replaced by stage"),
        "`loom {command}` reached a stub body instead of failing at parse: exit {code:?}, \
         stderr: {stderr}"
    );
}

#[test]
fn loom_test_and_stats_export_resolve() {
    assert_help_lists_flag(&["test", "--help"], "--timeout-secs");
    assert_missing_argument_fails_at_parse(&["test"], "command");
    assert_help_lists_flag(&["stats", "export", "--help"], "--out");
    assert_missing_argument_fails_at_parse(&["stats", "export"], "--out");
}
