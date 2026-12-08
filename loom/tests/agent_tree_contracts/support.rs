//! Fixture builders for the agent-tree contracts: Claude transcripts with
//! `agent-<id>.meta.json` sidecars for the live token flow, `loom usage` and
//! `loom subagents list`. Copied from `token_flow_contracts/support.rs` and
//! `usage_accounting_contracts/support.rs`, with a model parameter on the
//! transcript rows and sidecar writers added.

use chrono::{DateTime, SecondsFormat, Utc};
use loom::fs::session_files::save_session;
use loom::models::session::Session;
use loom::tokens::{scan_pass, AgentFlow, StageFlow, TokenFlow, TokenUsage};
use serde_json::{json, Value};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Output;
use tempfile::TempDir;

use crate::helpers;

pub const MAIN_MODEL: &str = "claude-opus-5-5";
pub const SUB_MODEL: &str = "claude-sonnet-5-5";

// ---------------------------------------------------------------- sidecars

/// A sidecar in Claude Code's shape: depth 1 without a parent, depth 2 with.
pub fn sidecar(agent_type: &str, parent: Option<&str>) -> Value {
    let mut value = json!({
        "agentType": agent_type,
        "description": "short-description-here",
        "model": "sonnet",
        "toolUseId": "toolu_0000000000000001",
        "requestShape": "background",
        "requestNonInteractive": true,
        "spawnDepth": if parent.is_some() { 2 } else { 1 },
    });
    if let Some(parent) = parent {
        value["parentAgentId"] = json!(parent);
    }
    value
}

/// Writes `<dir>/agent-<agent_id>.meta.json`.
pub fn write_sidecar(dir: &Path, agent_id: &str, value: &Value) {
    fs::create_dir_all(dir).expect("sidecar dir");
    fs::write(
        dir.join(format!("agent-{agent_id}.meta.json")),
        value.to_string(),
    )
    .expect("write sidecar");
}

/// Makes `<dir>/agent-<agent_id>.meta.json` a symlink to `target`, which
/// holds `value`.
pub fn symlink_sidecar(dir: &Path, agent_id: &str, target: &Path, value: &Value) {
    fs::create_dir_all(dir).expect("sidecar dir");
    fs::write(target, value.to_string()).expect("write symlink target");
    let link = dir.join(format!("agent-{agent_id}.meta.json"));
    std::os::unix::fs::symlink(target, link).expect("symlink sidecar");
}

// ---------------------------------------------------------- live token flow

/// One fixture work dir: `<tmp>/.loom/work`, Claude transcripts under
/// `<tmp>/claude`, Codex rollouts under `<tmp>/codex-sessions`.
pub struct Fx {
    pub tmp: TempDir,
    pub work_root: PathBuf,
}

/// Where a worker lives: its stage, Claude session uuid and loom session id.
pub struct Spot {
    pub stage: String,
    pub session: String,
    pub loom: String,
}

pub fn unix_now() -> i64 {
    Utc::now().timestamp()
}

pub fn usage(input: u64, cache_write: u64, cache_read: u64, output: u64) -> TokenUsage {
    TokenUsage {
        input,
        cache_write,
        cache_read,
        output,
    }
}

/// The sum of `parts`.
pub fn sum(parts: &[TokenUsage]) -> TokenUsage {
    let mut total = TokenUsage::default();
    for part in parts {
        total.add(part);
    }
    total
}

pub fn iso(ts: i64) -> String {
    DateTime::<Utc>::from_timestamp(ts, 0)
        .expect("timestamp in range")
        .to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn flow_usage_json(u: &TokenUsage) -> Value {
    json!({
        "input_tokens": u.input,
        "cache_creation_input_tokens": u.cache_write,
        "cache_read_input_tokens": u.cache_read,
        "cache_creation": {"ephemeral_5m_input_tokens": u.cache_write, "ephemeral_1h_input_tokens": 0},
        "output_tokens": u.output,
        "service_tier": "standard",
        "inference_geo": "not_available"
    })
}

/// A main-session assistant line carrying `usage`.
pub fn claude_line(msg_id: &str, ts: i64, u: &TokenUsage) -> String {
    json!({
        "type": "assistant",
        "timestamp": iso(ts),
        "sessionId": "01ed9f4c-608e-4e2c-8edf-05d26adcd4d6",
        "message": {"id": msg_id, "model": MAIN_MODEL, "usage": flow_usage_json(u)}
    })
    .to_string()
}

/// A subagent assistant line with the given model.
pub fn subagent_line(agent_id: &str, msg_id: &str, ts: i64, model: &str, u: &TokenUsage) -> String {
    json!({
        "type": "assistant",
        "timestamp": iso(ts),
        "isSidechain": true,
        "agentId": agent_id,
        "sessionId": "01ed9f4c-608e-4e2c-8edf-05d26adcd4d6",
        "message": {"id": msg_id, "model": model, "usage": flow_usage_json(u)}
    })
    .to_string()
}

/// Lines joined with a trailing newline after each.
pub fn body(lines: &[String]) -> String {
    lines.iter().map(|line| format!("{line}\n")).collect()
}

/// A Claude session uuid unique per index.
pub fn uuid(n: u32) -> String {
    format!("{n:08x}-608e-4e2c-8edf-05d26adcd4d6")
}

impl Fx {
    pub fn new() -> Self {
        let tmp = TempDir::new().expect("tempdir");
        let work_root = tmp.path().join(".loom").join("work");
        fs::create_dir_all(&work_root).expect("work root");
        fs::create_dir_all(tmp.path().join("claude")).expect("claude dir");
        fs::create_dir_all(tmp.path().join("codex-sessions")).expect("codex dir");
        Self { tmp, work_root }
    }

    pub fn path(&self, rel: &str) -> PathBuf {
        self.tmp.path().join(rel)
    }

    /// `<tmp>/claude/<session_uuid>/subagents`, where transcripts and
    /// sidecars of the session's subagents live.
    pub fn subagents_dir(&self, session_uuid: &str) -> PathBuf {
        self.path("claude").join(session_uuid).join("subagents")
    }

    /// Writes the stage's main transcript and a session record pointing at it.
    /// Returns the loom session id.
    pub fn add_stage(&self, stage_id: &str, session_uuid: &str, text: &str) -> String {
        let transcript = self.path("claude").join(format!("{session_uuid}.jsonl"));
        fs::write(&transcript, text).expect("write transcript");
        let mut session = Session::new();
        session.stage_id = Some(stage_id.to_string());
        session.transcript_path = Some(transcript.to_string_lossy().into_owned());
        save_session(&session, &self.work_root).expect("save session");
        session.id
    }

    /// Session `uuid(n)` of `stage`: its main transcript, with one request of
    /// `spent` at `ts`, and its session record.
    pub fn open(&self, stage: &str, n: u32, ts: i64, spent: &TokenUsage) -> Spot {
        let session = uuid(n);
        let main = body(&[claude_line(&format!("msg_main_{n}"), ts, spent)]);
        let loom = self.add_stage(stage, &session, &main);
        Spot {
            stage: stage.to_owned(),
            session,
            loom,
        }
    }

    /// `add_worker` plus the sidecar `meta`, whose `agentType` is the ledger's
    /// agent type.
    pub fn add_agent(&self, at: &Spot, agent: &str, meta: &Value, ts: i64, spent: &TokenUsage) {
        let agent_type = meta["agentType"].as_str().expect("sidecar agentType");
        self.add_worker(at, agent, agent_type, ts, spent);
        write_sidecar(&self.subagents_dir(&at.session), agent, meta);
    }

    /// A subagent transcript with one request of `spent` at `ts`, and its
    /// started-agent ledger row.
    pub fn add_worker(
        &self,
        at: &Spot,
        agent: &str,
        agent_type: &str,
        ts: i64,
        spent: &TokenUsage,
    ) {
        let line = subagent_line(agent, &format!("msg_{agent}"), ts, SUB_MODEL, spent);
        let dir = self.subagents_dir(&at.session);
        fs::create_dir_all(&dir).expect("subagents dir");
        fs::write(dir.join(format!("agent-{agent}.jsonl")), body(&[line])).expect("subagent file");
        self.add_start_row(at, agent, agent_type);
    }

    fn add_start_row(&self, at: &Spot, agent: &str, agent_type: &str) {
        let row = json!({
            "agent_id": agent, "agent_type": agent_type, "stage_id": at.stage,
            "parent_session_id": at.session, "loom_session_id": at.loom, "ts": iso(unix_now()),
        });
        let dir = self.work_root.join("subagents").join(&at.stage);
        fs::create_dir_all(&dir).expect("ledger dir");
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("starts.jsonl"))
            .expect("open for append");
        file.write_all(format!("{row}\n").as_bytes())
            .expect("append");
    }

    pub fn scan(&self, now: i64) -> TokenFlow {
        scan_pass(&self.work_root, Some(&self.path("codex-sessions")), now).expect("scan_pass")
    }
}

pub fn stage<'a>(flow: &'a TokenFlow, stage_id: &str) -> &'a StageFlow {
    flow.stages
        .iter()
        .find(|stage| stage.stage_id == stage_id)
        .unwrap_or_else(|| panic!("stage {stage_id} missing from {flow:?}"))
}

/// The stage's agent with id `id`.
pub fn agent<'a>(stage: &'a StageFlow, id: &str) -> &'a AgentFlow {
    stage
        .agents
        .iter()
        .find(|agent| agent.id == id)
        .unwrap_or_else(|| panic!("agent {id} missing from {stage:?}"))
}

/// The `parent` key of the agent row as the flow publishes it as JSON; a row
/// without the key fails the test.
pub fn parent(agent: &AgentFlow) -> Value {
    let row = serde_json::to_value(agent).expect("agent row as JSON");
    row.get("parent")
        .cloned()
        .unwrap_or_else(|| panic!("agent row has no parent key: {row}"))
}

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
