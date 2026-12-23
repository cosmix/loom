//! Contract `watch-queue-and-probe-resolve`: `loom subagents probe` exists and
//! takes `--provider`. `loom subagents watch` takes `--queue`, which conflicts
//! with `--worker` in either order, while `--worker` alone still parses.
//! Exit 2 alone proves nothing, so conflicts are matched on clap's wording.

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

/// The flag and the entry are registered: neither error clap gives for an unknown one.
fn assert_parses(run: &Output) {
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(
        !stderr.contains("unexpected argument") && !stderr.contains("unrecognized subcommand"),
        "a subcommand or flag does not parse: exit {:?}, stderr {stderr}",
        run.status.code()
    );
}

/// `args` exits 0 and its help lists every flag of `flags`.
fn assert_help_lists(args: &[&str], flags: &[&str]) {
    let help = loom(args);
    assert_parses(&help);
    let stdout = String::from_utf8_lossy(&help.stdout);
    assert!(
        help.status.success() && flags.iter().all(|flag| stdout.contains(flag)),
        "`loom {}` must exit 0 and list {flags:?}: exit {:?}, stdout {stdout}, stderr {}",
        args.join(" "),
        help.status.code(),
        String::from_utf8_lossy(&help.stderr)
    );
}

#[test]
fn watch_queue_and_probe_resolve() {
    assert_help_lists(&["subagents", "probe", "--help"], &["--provider"]);
    assert_help_lists(&["subagents", "watch", "--help"], &["--queue", "--worker"]);

    let forward = loom(&["subagents", "watch", "--queue", "--worker", "claude:x"]);
    let reverse = loom(&["subagents", "watch", "--worker", "claude:x", "--queue"]);
    for run in [&forward, &reverse] {
        assert_parses(run);
        let stderr = String::from_utf8_lossy(&run.stderr).into_owned();
        assert!(
            run.status.code() == Some(2)
                && ["cannot be used with", "--queue", "--worker"]
                    .iter()
                    .all(|word| stderr.contains(word)),
            "`--queue` and `--worker` must be a clap conflict with exit 2: exit {:?}, stderr {stderr}",
            run.status.code()
        );
    }

    let control = loom(&["subagents", "watch", "--worker", "claude:x"]);
    let control_err = String::from_utf8_lossy(&control.stderr).into_owned();
    assert!(
        control.status.code() == Some(5) && !control_err.contains("cannot be used with"),
        "`loom subagents watch --worker claude:x` must exit 5 outside a stage: exit {:?}, stderr {control_err}",
        control.status.code()
    );
}
