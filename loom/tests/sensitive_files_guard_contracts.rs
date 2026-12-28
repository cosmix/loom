//! Contracts for `loom hook run sensitive-files` against the built binary: exit 2 with a tagged
//! stderr line for Claude Code and Codex, a strict JSON deny on stdout for agy, and the user's
//! allow list read from `~/.loom/config.toml`.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde_json::{json, Value};
use tempfile::TempDir;

struct Outcome {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

struct Project {
    _temp: TempDir,
    root: PathBuf,
    home: PathBuf,
}

impl Project {
    fn new() -> Self {
        let temp = tempfile::tempdir().expect("temp dir");
        let base = fs::canonicalize(temp.path()).expect("physical temp dir");
        let (root, home) = (base.join("proj"), base.join("home"));
        fs::create_dir_all(&root).expect("project");
        fs::create_dir_all(home.join(".loom")).expect("home");
        fs::write(root.join(".env"), "KEY=fake-secret\n").expect("env file");
        Project {
            _temp: temp,
            root,
            home,
        }
    }

    /// Runs `loom hook run <args>` with a cleared environment.
    fn run(&self, args: &[&str], payload: &str) -> Outcome {
        let mut child = Command::new(env!("CARGO_BIN_EXE_loom"))
            .args(["hook", "run"])
            .args(args)
            .current_dir(&self.root)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", &self.home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn loom");
        // The child may exit without reading its payload.
        match child
            .stdin
            .take()
            .expect("stdin")
            .write_all(payload.as_bytes())
        {
            Err(err) if err.kind() != ErrorKind::BrokenPipe => panic!("payload: {err}"),
            _ => {}
        }
        let output = child.wait_with_output().expect("wait for loom");
        Outcome {
            code: output.status.code(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        }
    }

    fn call(&self, tool: &str, input: Value) -> Outcome {
        let payload = json!({"tool_name": tool, "tool_input": input, "cwd": self.root});
        self.run(&["sensitive-files"], &payload.to_string())
    }

    fn agy(&self, name: &str, args: Value) -> Outcome {
        let payload = json!({
            "cwd": self.root,
            "hookEventName": "PreToolUse",
            "toolCall": {"name": name, "args": args},
        });
        self.run(&["sensitive-files", "--agy"], &payload.to_string())
    }
}

#[test]
fn a_sensitive_call_exits_two_and_never_shows_the_contents() {
    let project = Project::new();
    let patch = "*** Begin Patch\n*** Update File: .env\n*** End Patch";
    for (tool, input) in [
        ("Read", json!({"file_path": ".env"})),
        ("Bash", json!({"command": "cat .env"})),
        ("Bash", json!({"command": "grep -r KEY ."})),
        ("apply_patch", json!({"command": patch})),
    ] {
        let outcome = project.call(tool, input);
        assert_eq!(outcome.code, Some(2), "{tool}: {}", outcome.stderr);
        assert!(
            outcome
                .stderr
                .starts_with("[sensitive-files/sensitive-file] "),
            "{tool}: {}",
            outcome.stderr
        );
        assert!(!outcome.stderr.contains("fake-secret"));
        assert_eq!(outcome.stdout, "");
    }
    let listed = project.call("Bash", json!({"command": "ls -la .env"}));
    assert_eq!((listed.code, listed.stderr.as_str()), (Some(0), ""));
}

#[test]
fn agy_reads_a_strict_deny_and_silence() {
    let project = Project::new();
    for denied in [
        project.agy("read_file", json!({"Path": project.root.join(".env")})),
        project.agy("run_command", json!({"CommandLine": "cat .env"})),
        project.run(&["sensitive-files", "--agy"], "not json"),
    ] {
        assert_eq!((denied.code, denied.stderr.as_str()), (Some(0), ""));
        let answer: Value = serde_json::from_str(&denied.stdout).expect("a JSON answer");
        let object = answer.as_object().expect("an object");
        assert_eq!(object.len(), 2, "{answer}");
        assert_eq!(answer["decision"], "deny");
        assert!(answer["reason"].is_string());
    }
    let allowed = project.agy("run_command", json!({"CommandLine": "touch x"}));
    assert_eq!(
        (
            allowed.code,
            allowed.stdout.as_str(),
            allowed.stderr.as_str()
        ),
        (Some(0), "", "")
    );
}

#[test]
fn agy_with_another_guard_is_a_usage_error() {
    let outcome = Project::new().run(&["prefer-modern-tools", "--agy"], "{}");
    assert_eq!(outcome.code, Some(2));
    assert_eq!(outcome.stdout, "");
    assert!(outcome.stderr.contains("--agy"), "{}", outcome.stderr);
}

#[test]
fn a_broken_user_config_keeps_the_tag_first() {
    let project = Project::new();
    for config in [
        "[guard\n",
        "[guard]\nsensitive_files_allow = \"*.{pem,key}\"\n",
        "[update]\ncheck = 7\n",
    ] {
        fs::write(project.home.join(".loom/config.toml"), config).expect("user config");
        let outcome = project.call("Read", json!({"file_path": ".env"}));
        assert_eq!(outcome.code, Some(2), "{config}: {}", outcome.stderr);
        assert!(
            outcome
                .stderr
                .starts_with("[sensitive-files/sensitive-file] "),
            "{config}: {}",
            outcome.stderr
        );
    }
}

#[test]
fn the_users_allow_list_opens_a_file() {
    let project = Project::new();
    let config = "[guard]\nsensitive_files_allow = \".env\"\n";
    fs::write(project.home.join(".loom/config.toml"), config).expect("user config");
    let outcome = project.call("Read", json!({"file_path": ".env"}));
    assert_eq!(outcome.code, Some(0), "{}", outcome.stderr);
}
