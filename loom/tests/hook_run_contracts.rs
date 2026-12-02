//! Contracts for `loom hook run <name>`: the guard entry reads one PreToolUse payload from stdin,
//! exits 0 to allow and 2 to block, and tags the first stderr line `[<name>/<rule>]`.
//!
//! The command text of each case is fed to git-add-guard, which needs no LOOM_ variable, so the
//! cases exercise the shell lexer through a black-box run of the binary.

use std::io::{ErrorKind, Write};
use std::process::{Command, Stdio};

const DANGEROUS_ADD: &str = "[git-add-guard/dangerous-add]";

struct Outcome {
    code: Option<i32>,
    stderr: String,
}

impl Outcome {
    fn first_line(&self) -> &str {
        self.stderr.lines().next().unwrap_or("")
    }
}

/// Runs `loom hook run <name>` with a Bash payload for `command`, every LOOM_ variable cleared,
/// from an empty directory outside any repository.
fn run_hook(name: &str, command: &str) -> Outcome {
    let dir = tempfile::tempdir().expect("temp dir");
    let payload = serde_json::json!({
        "tool_name": "Bash",
        "tool_input": { "command": command },
    })
    .to_string();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_loom"));
    cmd.args(["hook", "run", name])
        .current_dir(dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("LOOM_") {
            cmd.env_remove(key);
        }
    }
    let mut child = cmd.spawn().expect("spawn loom");
    let mut stdin = child.stdin.take().expect("stdin");
    // The child may exit without reading its payload; a broken pipe here is not a failure.
    match stdin.write_all(payload.as_bytes()) {
        Err(err) if err.kind() != ErrorKind::BrokenPipe => {
            panic!("writing the payload failed: {err}")
        }
        _ => {}
    }
    drop(stdin);
    let output = child.wait_with_output().expect("wait for loom");
    Outcome {
        code: output.status.code(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn assert_dangerous_add(command: &str) {
    let outcome = run_hook("git-add-guard", command);
    assert_eq!(
        outcome.code,
        Some(2),
        "git-add-guard must block {command:?}; stderr: {}",
        outcome.stderr
    );
    assert_eq!(
        outcome.first_line(),
        DANGEROUS_ADD,
        "first stderr line for {command:?}; stderr: {}",
        outcome.stderr
    );
}

#[test]
fn ansi_c_quote_ends_after_an_escaped_quote() {
    // In $'..' the backslash escapes the quote, so the string is one quote character and
    // `git add -A` runs after the `;`. The trailing `#'` is a comment.
    assert_dangerous_add(r"echo $'\'' ; git add -A #'");
}

#[test]
fn quoted_heredoc_marker_does_not_swallow_the_next_line() {
    assert_dangerous_add("echo '<<EOF'\ngit add -A");
}

#[test]
fn line_continuation_joins_the_command_word() {
    assert_dangerous_add("git \\\nadd -A");
}

#[test]
fn unknown_guard_name_allows() {
    let outcome = run_hook("no-such-guard", "ls");
    assert_eq!(
        outcome.code,
        Some(0),
        "an unknown guard name must allow; stderr: {}",
        outcome.stderr
    );
    assert!(
        outcome.stderr.contains("unknown hook"),
        "stderr must say the hook is unknown: {}",
        outcome.stderr
    );
}

#[test]
fn unterminated_quote_blocks_as_unparsed() {
    let outcome = run_hook("git-add-guard", "git add -A 'unterminated");
    assert_eq!(
        outcome.code,
        Some(2),
        "an unparsable command must block; stderr: {}",
        outcome.stderr
    );
    assert!(
        outcome
            .first_line()
            .starts_with("[git-add-guard/unparsed] "),
        "first stderr line must carry the unparsed tag and a message: {}",
        outcome.stderr
    );
}

#[test]
fn quoted_text_and_safe_adds_are_allowed() {
    for command in [
        "echo 'git add -A'",
        "git commit -m \"run git add -A later\"",
        "git add ./file",
        "cargo add serde",
    ] {
        let outcome = run_hook("git-add-guard", command);
        assert_eq!(
            outcome.code,
            Some(0),
            "git-add-guard must allow {command:?}; stderr: {}",
            outcome.stderr
        );
        assert_eq!(outcome.stderr, "", "stderr for {command:?} must be empty");
    }
}
