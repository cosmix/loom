//! The `loom usage` and `loom subagents list` half of the agent-tree contracts'
//! helpers: a scratch root, Claude transcript writers and the teams lookup.

use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;
use tempfile::TempDir;

use crate::helpers;
use crate::support::write_sidecar;

// ------------------------------------------------------------ loom usage

/// A scratch root holding HOME/LOOM_HOME config, the Claude root and project
/// directories.
pub struct Scratch {
    pub dir: TempDir,
}

impl Scratch {
    pub fn new() -> Self {
        let dir = TempDir::new().expect("create scratch root");
        fs::write(dir.path().join("config.toml"), "[update]\ncheck = false\n").unwrap();
        Self { dir }
    }

    pub fn path(&self, name: &str) -> PathBuf {
        let path = self.dir.path().join(name);
        fs::create_dir_all(&path).unwrap();
        path
    }

    /// A project directory holding `.loom/work/`.
    pub fn project(&self, name: &str) -> PathBuf {
        let project = self.path(name);
        fs::create_dir_all(project.join(".loom/work")).unwrap();
        project
    }

    /// Runs `loom usage --json <args>` and returns the decoded stdout.
    pub fn usage(&self, args: &[&str]) -> Value {
        let output = self.run(&["usage"], args, &["--json"]);
        serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
            panic!(
                "usage stdout must be JSON: {error}; stderr={}",
                String::from_utf8_lossy(&output.stderr)
            )
        })
    }

    /// Runs `loom usage <args>` and returns its text report.
    pub fn usage_text(&self, args: &[&str]) -> String {
        let output = self.run(&["usage"], args, &[]);
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    /// Runs `loom subagents list --dir <dir> --debounce 100000 [extra]`.
    pub fn list(&self, dir: &Path, extra: &[&str]) -> Output {
        let args = ["--dir", path_str(dir), "--debounce", "100000"];
        self.run(&["subagents", "list"], &args, extra)
    }

    /// Runs loom with HOME and LOOM_HOME redirected to the scratch root and
    /// asserts that it exits 0.
    fn run(&self, command: &[&str], args: &[&str], tail: &[&str]) -> Output {
        let mut cmd = helpers::loom_cmd();
        helpers::clear_relay_env(&mut cmd);
        cmd.args(command).args(args).args(tail);
        cmd.env("HOME", self.dir.path())
            .env("LOOM_HOME", self.dir.path())
            .current_dir(self.dir.path());
        let output = cmd.output().expect("execute loom");
        assert!(
            output.status.success(),
            "loom {command:?} {args:?} {tail:?} failed: stderr={}",
            String::from_utf8_lossy(&output.stderr)
        );
        output
    }
}

/// The Claude project slug: the canonical path with '/' and '.' as '-'.
pub fn slug(project: &Path) -> String {
    fs::canonicalize(project)
        .unwrap()
        .to_string_lossy()
        .replace(['/', '.'], "-")
}

pub fn path_str(path: &Path) -> &str {
    path.to_str().expect("utf-8 path")
}

/// Writes `lines`, each followed by a newline, creating parent directories.
pub fn write_lines(path: &Path, lines: &[String]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let body: String = lines.iter().map(|line| format!("{line}\n")).collect();
    fs::write(path, body).unwrap();
}

fn usage_json(input: u64, output: u64) -> Value {
    json!({
        "input_tokens": input,
        "cache_creation_input_tokens": 0,
        "cache_read_input_tokens": 0,
        "output_tokens": output
    })
}

/// A main-session assistant row on `model`.
pub fn assistant(session: &str, id: &str, ts: &str, model: &str, output: u64) -> String {
    json!({
        "type": "assistant",
        "timestamp": ts,
        "sessionId": session,
        "requestId": format!("req_{id}"),
        "message": {"id": id, "model": model, "content": [], "usage": usage_json(10, output)}
    })
    .to_string()
}

/// A subagent assistant row on `model`.
pub fn subagent(
    session: &str,
    agent: &str,
    id: &str,
    ts: &str,
    model: &str,
    output: u64,
) -> String {
    json!({
        "type": "assistant",
        "timestamp": ts,
        "isSidechain": true,
        "agentId": agent,
        "sessionId": session,
        "requestId": format!("req_{id}"),
        "message": {"id": id, "model": model, "content": [], "usage": usage_json(10, output)}
    })
    .to_string()
}

/// One Claude session of `project` under `claude`: `<slug>/<session>.jsonl`
/// and `<slug>/<session>/subagents/`.
pub struct ClaudeSession {
    pub dir: PathBuf,
    pub session: String,
}

impl ClaudeSession {
    pub fn new(claude: &Path, project: &Path, session: &str) -> Self {
        Self {
            dir: claude.join(slug(project)),
            session: session.to_owned(),
        }
    }

    pub fn subagents(&self) -> PathBuf {
        self.dir.join(&self.session).join("subagents")
    }

    /// The main transcript: one request per timestamp on `model`.
    pub fn main(&self, model: &str, stamps: &[&str]) {
        let lines = self.rows(
            stamps,
            |id, ts| assistant(&self.session, id, ts, model, 5),
            "main",
        );
        write_lines(&self.dir.join(format!("{}.jsonl", self.session)), &lines);
    }

    /// A subagent transcript (one request of `output` tokens per timestamp on
    /// `model`) and its sidecar.
    pub fn agent(&self, agent: &str, model: &str, stamps: &[&str], output: u64, meta: &Value) {
        let lines = self.rows(
            stamps,
            |id, ts| subagent(&self.session, agent, id, ts, model, output),
            agent,
        );
        write_lines(
            &self.subagents().join(format!("agent-{agent}.jsonl")),
            &lines,
        );
        write_sidecar(&self.subagents(), agent, meta);
    }

    fn rows(&self, stamps: &[&str], row: impl Fn(&str, &str) -> String, tag: &str) -> Vec<String> {
        stamps
            .iter()
            .enumerate()
            .map(|(n, ts)| row(&format!("msg_{tag}_{n}"), ts))
            .collect()
    }
}

/// The `agents.teams` row whose `lead_agent_id` is `lead`.
pub fn team<'a>(report: &'a Value, lead: &str) -> &'a Value {
    report["agents"]["teams"]
        .as_array()
        .unwrap_or_else(|| panic!("no agents.teams in {}", report["agents"]))
        .iter()
        .find(|row| row["lead_agent_id"] == lead)
        .unwrap_or_else(|| panic!("no team row for {lead} in {}", report["agents"]))
}
