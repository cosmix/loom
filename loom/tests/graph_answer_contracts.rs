//! Contracts for `loom hook run graph-answer`: for a Bash rg/grep search or a
//! Grep tool call whose pattern is one identifier the source graph defines,
//! the PreToolUse hook names the definition site as advisory context, once per
//! identifier per agent, and stays silent for every other pattern.
//!
//! The fixture defines `loom` and `use` as Python functions, so a guard that
//! takes the first word of a regex or a phrase as a symbol would answer.

#[path = "integration/helpers.rs"]
// only loom_cmd() is used; the shared module serves the integration target
#[allow(dead_code)]
mod helpers;
use crate::helpers::test_support;
use test_support::git_repo::{git, TestRepo};

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::Path;
use std::process::Stdio;

use serde_json::{json, Value};
use tempfile::{Builder, TempDir};

const BILLING_RS: &str = "pub struct Ledger {\n    pub items: Vec<u64>,\n}\n\n\
                          pub fn compute_total(ledger: &Ledger) -> u64 {\n    \
                          ledger.items.iter().sum()\n}\n";
const REPORT_PY: &str = "def loom():\n    return 1\n\n\ndef use():\n    return 2\n";
const FORMAT_TS: &str =
    "export function formatTotal(total: number): string {\n  return `${total}`;\n}\n";
/// Where the fixture defines `compute_total`.
const DEFINITION_SITE: &str = "src/billing.rs:5";

/// A committed three-language repository whose graph was built once with a
/// writable cache, plus a separate TMPDIR holding the hook's session ledgers.
struct Fixture {
    repo: TempDir,
    tmp: TempDir,
}

impl Fixture {
    fn new() -> Self {
        let repo = Builder::new()
            .prefix("loom-graph-answer-")
            .tempdir_in(std::env::temp_dir())
            .expect("create scratch repository");
        let root = repo.path();
        TestRepo::builder().no_seed().init_in(root);
        for (path, body) in [
            ("src/billing.rs", BILLING_RS),
            ("tools/report.py", REPORT_PY),
            ("web/format.ts", FORMAT_TS),
        ] {
            let full = root.join(path);
            fs::create_dir_all(full.parent().expect("parent")).expect("create dirs");
            fs::write(&full, body).expect("write fixture file");
        }
        git(root, &["add", "-A"]);
        git(root, &["commit", "-q", "-m", "seed"]);
        test_support::write_main_checkout_identity(root, &root.join(".loom/work"));
        build_graph(root);
        let tmp = TempDir::new().expect("ledger TMPDIR");
        Self { repo, tmp }
    }

    /// Runs the hook with one PreToolUse payload; returns (exit code, stdout).
    fn hook(&self, session: &str, tool: &str, input: Value) -> (Option<i32>, String) {
        let payload = json!({
            "session_id": session,
            "agent_id": "agent-1",
            "hook_event_name": "PreToolUse",
            "cwd": self.repo.path(),
            "tool_name": tool,
            "tool_input": input,
        });
        let mut child = helpers::loom_cmd()
            .args(["hook", "run", "graph-answer"])
            .current_dir(self.repo.path())
            .env("TMPDIR", self.tmp.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn loom hook run");
        let mut stdin = child.stdin.take().expect("stdin");
        match stdin.write_all(payload.to_string().as_bytes()) {
            Err(err) if err.kind() != ErrorKind::BrokenPipe => panic!("write payload: {err}"),
            _ => {}
        }
        drop(stdin);
        let output = child.wait_with_output().expect("wait for loom");
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        (output.status.code(), stdout)
    }

    fn bash(&self, session: &str, command: &str) -> (Option<i32>, String) {
        self.hook(session, "Bash", json!({ "command": command }))
    }
}

fn build_graph(root: &Path) {
    let output = helpers::loom_cmd()
        .args(["map", "--find-all", "compute_total"])
        .current_dir(root)
        .output()
        .expect("spawn loom map");
    assert!(
        output.status.success(),
        "building the graph failed: stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// The `additionalContext` of the single advisory JSON line on stdout.
fn additional_context(code: Option<i32>, stdout: &str) -> String {
    assert_eq!(code, Some(0), "graph-answer never blocks; stdout: {stdout}");
    let lines: Vec<&str> = stdout.lines().filter(|l| !l.trim().is_empty()).collect();
    assert_eq!(lines.len(), 1, "expected one JSON line, got: {stdout:?}");
    let value: Value = serde_json::from_str(lines[0])
        .unwrap_or_else(|e| panic!("stdout is not JSON ({e}): {stdout}"));
    let output = &value["hookSpecificOutput"];
    assert_eq!(output["hookEventName"], json!("PreToolUse"), "{value}");
    let context = output["additionalContext"].as_str().unwrap_or_default();
    assert!(context.starts_with("LOOM_HOOK_WARN: "), "{value}");
    context.to_string()
}

fn assert_names_definition(code: Option<i32>, stdout: &str) {
    let context = additional_context(code, stdout);
    assert!(
        context.contains("compute_total") && context.contains(DEFINITION_SITE),
        "the answer must name compute_total's definition at {DEFINITION_SITE}: {context}"
    );
}

fn assert_silent(code: Option<i32>, stdout: &str, what: &str) {
    assert_eq!(code, Some(0), "graph-answer never blocks ({what})");
    assert_eq!(stdout.trim(), "", "no answer expected for {what}");
}

#[test]
fn rg_for_a_defined_function_names_its_definition_site() {
    let fx = Fixture::new();

    let (code, stdout) = fx.bash("site", "rg -n 'fn compute_total' src/");

    assert_names_definition(code, &stdout);
}

#[test]
fn patterns_that_are_not_one_identifier_get_no_answer() {
    let fx = Fixture::new();
    // Control: the guard answers a bare identifier in this repository.
    let (code, stdout) = fx.bash("control", "rg -n compute_total src/");
    assert_names_definition(code, &stdout);

    for (session, command) in [
        ("regex", "rg -n 'compute_total.*failed' src/"),
        ("phrase", "rg -n 'loom map' src/"),
        ("anchored", "rg -n '^use ' tools/"),
    ] {
        let (code, stdout) = fx.bash(session, command);
        assert_silent(code, &stdout, command);
    }
}

#[test]
fn the_same_symbol_is_answered_once_per_agent() {
    let fx = Fixture::new();
    let command = "rg -n 'fn compute_total' src/";

    let (first_code, first) = fx.bash("repeat", command);
    let (second_code, second) = fx.bash("repeat", command);

    assert_names_definition(first_code, &first);
    assert_silent(
        second_code,
        &second,
        "a symbol this agent was already given",
    );
}

#[test]
fn grep_tool_search_for_a_defined_function_names_its_definition_site() {
    let fx = Fixture::new();

    let (code, stdout) = fx.hook(
        "grep-tool",
        "Grep",
        json!({ "pattern": "compute_total", "path": "src" }),
    );

    assert_names_definition(code, &stdout);
}
