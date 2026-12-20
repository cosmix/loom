//! `loom ask --backend agy` through the real command path. `ask` installs a
//! process-wide interrupt handler, so each case runs the command in a child
//! process: the same test function is the child when `CASE_ENV` is set.

use std::ffi::OsStr;
use std::path::Path;

use crate::agy::print::{
    AgyRunEnd, AgyUsage, PrintEnd, PrintOutcome, PrintRequest, PrintStatus, PrintStop,
};
use crate::pressure::agy_env::test_support::{
    dispatch_and_exit, install, native, no_codex, recording_spawn, run_in_child, CASE_ENV,
};
use crate::pressure::agy_review::{AgyProcess, AgySpawn};

const CAPTURE_ENV: &str = "LOOM_TEST_AGY_CAPTURE";
const MODULE: &str = "commands::ask::dispatch_tests";

/// A finished run with the usage the token mapping is checked against; the
/// request is still recorded through the shared seam.
struct Counted(PrintOutcome);

impl AgyProcess for Counted {
    fn is_finished(&self) -> bool {
        true
    }

    fn wait(self: Box<Self>) -> PrintEnd {
        AgyRunEnd::Exited(Ok(self.0))
    }
}

fn counted_spawn(request: &PrintRequest, stop: &PrintStop) -> anyhow::Result<Box<dyn AgyProcess>> {
    recording_spawn(request, stop)?;
    Ok(Box::new(Counted(PrintOutcome {
        status: PrintStatus::Success,
        response: "1. a finding".to_owned(),
        usage: AgyUsage {
            input_tokens: 1000,
            output_tokens: 50,
            thinking_tokens: 20,
            cache_read_tokens: 400,
            total_tokens: 1050,
        },
        finished_reason: None,
        error: None,
        duration_secs: 0.5,
    })))
}

/// The child side: seam installed, command run, process exited.
fn child(args: &[&str], spawn: AgySpawn) -> ! {
    let _installed = install(native, spawn, no_codex);
    let mut argv = vec!["loom", "ask"];
    argv.extend_from_slice(args);
    dispatch_and_exit(&argv)
}

struct Run {
    output: std::process::Output,
    capture: Option<String>,
    project: std::path::PathBuf,
    _dirs: (tempfile::TempDir, tempfile::TempDir),
}

fn parent(test: &str) -> Run {
    let project = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    std::fs::write(project.path().join("README.md"), "# readme\n").unwrap();
    let capture = project.path().join("capture.txt");
    let output = run_in_child(
        &format!("{MODULE}::{test}"),
        &[
            (CASE_ENV, OsStr::new("1")),
            (CAPTURE_ENV, capture.as_os_str()),
            ("LOOM_HOME", home.path().as_os_str()),
        ],
        project.path(),
    );
    Run {
        output,
        capture: std::fs::read_to_string(&capture).ok(),
        project: project.path().to_path_buf(),
        _dirs: (project, home),
    }
}

fn field<'a>(capture: &'a str, key: &str) -> &'a str {
    capture
        .lines()
        .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
        .unwrap_or_else(|| panic!("no {key} in {capture}"))
}

fn stdout(run: &Run) -> String {
    String::from_utf8_lossy(&run.output.stdout).into_owned()
}

fn stderr(run: &Run) -> String {
    String::from_utf8_lossy(&run.output.stderr).into_owned()
}

#[test]
fn ask_dispatch_agy_default_model_reaches_launch() {
    let args = [
        "--backend",
        "agy",
        "--question",
        "q",
        "--paths",
        "README.md",
    ];
    if std::env::var_os(CASE_ENV).is_some() {
        child(&args, recording_spawn);
    }
    let run = parent("ask_dispatch_agy_default_model_reaches_launch");
    assert_eq!(run.output.status.code(), Some(0), "{}", stderr(&run));
    let capture = run.capture.as_deref().expect("the seam recorded a request");
    assert_eq!(field(capture, "model"), "gemini-helium");
    assert_eq!(field(capture, "effort"), "low");
    assert_eq!(field(capture, "writable"), "false");
    assert_eq!(field(capture, "cwd_entries"), "0");
    assert_ne!(Path::new(field(capture, "cwd")), run.project);
    assert!(stdout(&run).contains("1. a finding"), "{}", stdout(&run));
}

#[test]
fn ask_dispatch_agy_model_override_reaches_launch() {
    let args = [
        "--backend",
        "agy",
        "--question",
        "q",
        "--paths",
        "README.md",
        "--model",
        "gemini-4-neon",
        "--json",
    ];
    if std::env::var_os(CASE_ENV).is_some() {
        child(&args, counted_spawn);
    }
    let run = parent("ask_dispatch_agy_model_override_reaches_launch");
    assert_eq!(run.output.status.code(), Some(0), "{}", stderr(&run));
    let capture = run.capture.as_deref().expect("the seam recorded a request");
    assert_eq!(field(capture, "model"), "gemini-4-neon");
    assert_eq!(field(capture, "effort"), "low");
    let out = stdout(&run);
    let line = out
        .lines()
        .find(|l| l.starts_with('{'))
        .expect("a JSON line");
    let reply: serde_json::Value = serde_json::from_str(line).unwrap();
    assert_eq!(reply["backend"], "agy");
    assert_eq!(reply["model"], "gemini-4-neon");
    assert_eq!(reply["input_tokens"], 600);
    assert_eq!(reply["cache_read_tokens"], 400);
    assert_eq!(reply["output_tokens"], 50);
}

#[test]
fn ask_dispatch_agy_unknown_model_never_spawns() {
    let args = [
        "--backend",
        "agy",
        "--question",
        "q",
        "--paths",
        "README.md",
        "--model",
        "gemini-pro",
    ];
    if std::env::var_os(CASE_ENV).is_some() {
        child(&args, recording_spawn);
    }
    let run = parent("ask_dispatch_agy_unknown_model_never_spawns");
    assert_eq!(run.output.status.code(), Some(1), "{}", stderr(&run));
    assert!(
        stderr(&run).contains("unknown agy model"),
        "{}",
        stderr(&run)
    );
    assert!(run.capture.is_none(), "an unknown model must not spawn");
}
