//! Contract `removed-commands-are-unknown`: `loom context` is gone from the
//! command line, while `loom knowledge context`, `loom skill-index`,
//! `loom hook project-types` and `loom hook idle-stop` still parse.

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

#[test]
fn removed_context_command_is_unknown_and_its_neighbours_still_parse() {
    let removed = loom(&["context", "record-edit", "--stage", "s1", "--path", "a.rs"]);
    let stderr = String::from_utf8_lossy(&removed.stderr);
    assert!(
        !removed.status.success(),
        "`loom context record-edit` still parses and runs: exit {:?}, stderr {stderr}",
        removed.status.code()
    );
    assert!(
        stderr.contains("unrecognized subcommand") && stderr.contains("context"),
        "`loom context` must fail as an unknown subcommand at parse time, got: {stderr}"
    );

    for control in [
        ["hook", "idle-stop", "--help"].as_slice(),
        ["knowledge", "context", "--help"].as_slice(),
        ["skill-index", "--help"].as_slice(),
        ["hook", "project-types", "--help"].as_slice(),
    ] {
        let run = loom(control);
        assert!(
            run.status.success(),
            "`loom {}` must still parse: exit {:?}, stderr {}",
            control.join(" "),
            run.status.code(),
            String::from_utf8_lossy(&run.stderr)
        );
    }
}
