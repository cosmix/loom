//! TempDir fixtures shared by the tracker's unit tests. Lines follow the
//! samples captured in the token-flow spec (common.md section 5).

use super::accumulate::MESSAGE_TABLE_CAP;
use super::model::{AgentFlow, AgentKind, StageFlow, TokenFlow, TokenUsage};
use super::tracker::scan_pass;
use crate::fs::session_files::save_session;
use crate::models::session::Session;
use crate::native_worker::model::{NativeEvent, NativeManifest, Provider, NATIVE_DEADLINE_SECS};
use crate::native_worker::store::{create_invocation, EventLog};
use crate::test_native_seed::seed_invocation;
use chrono::{DateTime, SecondsFormat, Utc};
use serde_json::json;
use sha2::Digest;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

pub(super) const SESSION_UUID: &str = "01ed9f4c-608e-4e2c-8edf-05d26adcd4d6";
pub(super) const THREAD_ID: &str = "01a1396b-2aa4-7d93-9e18-d54685ff45df";

/// `<tmp>/.loom/work` as the work root, transcripts under `<tmp>/claude`,
/// rollouts under `<tmp>/codex-sessions`.
pub(super) struct Fixture {
    pub(super) tmp: TempDir,
    pub(super) work_root: PathBuf,
}

pub(super) fn usage(input: u64, cache_write: u64, cache_read: u64, output: u64) -> TokenUsage {
    TokenUsage {
        input,
        cache_write,
        cache_read,
        output,
    }
}

pub(super) fn unix_now() -> i64 {
    Utc::now().timestamp()
}

fn iso(ts: i64) -> String {
    DateTime::<Utc>::from_timestamp(ts, 0)
        .expect("timestamp in range")
        .to_rfc3339_opts(SecondsFormat::Millis, true)
}

/// An assistant transcript line in the captured shape.
pub(super) fn claude_line(msg_id: &str, ts: i64, model: &str, u: &TokenUsage) -> String {
    json!({
        "type": "assistant", "timestamp": iso(ts), "isSidechain": false,
        "sessionId": SESSION_UUID,
        "message": {"id": msg_id, "model": model, "usage": {
            "input_tokens": u.input, "cache_creation_input_tokens": u.cache_write,
            "cache_read_input_tokens": u.cache_read,
            "cache_creation": {"ephemeral_5m_input_tokens": u.cache_write,
                "ephemeral_1h_input_tokens": 0},
            "output_tokens": u.output, "service_tier": "standard",
            "inference_geo": "not_available"}}
    })
    .to_string()
}

/// [`claude_line`] carrying a top-level `perTurnEffort`.
pub(super) fn claude_line_effort(
    msg_id: &str,
    ts: i64,
    model: &str,
    effort: &str,
    u: &TokenUsage,
) -> String {
    let mut line: serde_json::Value =
        serde_json::from_str(&claude_line(msg_id, ts, model, u)).expect("claude line is json");
    line["perTurnEffort"] = json!(effort);
    line.to_string()
}

/// A rollout `token_count` line with `total_token_usage`
/// `[input, cached_input, output]`.
pub(super) fn codex_count(ts: i64, [input, cached, output]: [u64; 3]) -> String {
    let total = json!({"input_tokens": input, "cached_input_tokens": cached,
        "cache_write_input_tokens": 0, "output_tokens": output,
        "reasoning_output_tokens": 0, "total_tokens": input + output});
    json!({"timestamp": iso(ts), "type": "event_msg", "payload": {"type": "token_count",
        "info": {"total_token_usage": total, "last_token_usage": total,
            "model_context_window": 475000}}})
    .to_string()
}

/// A transcript of [`MESSAGE_TABLE_CAP`] lines of one cache-write token each
/// with distinct 1200-character message ids: its agent's checkpointed table is
/// about 5 MB of JSON, so one fits `MAX_CHECKPOINT_BYTES` and two do not.
pub(super) fn bulky_body(tag: &str, now: i64) -> String {
    let one = usage(0, 1, 0, 0);
    let lines: Vec<String> = (0..MESSAGE_TABLE_CAP)
        .map(|n| {
            claude_line(
                &format!("{tag}{n:0>1200}"),
                now - 60,
                "claude-opus-5-6",
                &one,
            )
        })
        .collect();
    body(&lines)
}

/// Lines each followed by a newline.
pub(super) fn body(lines: &[String]) -> String {
    lines.iter().map(|line| format!("{line}\n")).collect()
}

pub(super) fn append(path: &Path, text: &str) {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .expect("open for append");
    file.write_all(text.as_bytes()).expect("append");
}

impl Fixture {
    pub(super) fn new() -> Self {
        let tmp = crate::test_private_dirs::private_tempdir();
        let work_root = tmp.path().join(".loom").join("work");
        fs::create_dir_all(&work_root).expect("work root");
        fs::create_dir_all(tmp.path().join("claude")).expect("claude dir");
        fs::create_dir_all(tmp.path().join("codex-sessions")).expect("codex dir");
        Self { tmp, work_root }
    }

    pub(super) fn transcript(&self, session_uuid: &str) -> PathBuf {
        self.tmp
            .path()
            .join("claude")
            .join(format!("{session_uuid}.jsonl"))
    }

    /// Writes a transcript and a session record of `stage_id` naming it.
    pub(super) fn add_session(&self, stage_id: &str, session_uuid: &str, text: &str) -> PathBuf {
        let transcript = self.transcript(session_uuid);
        fs::write(&transcript, text).expect("write transcript");
        let mut session = Session::new();
        session.stage_id = Some(stage_id.to_string());
        session.transcript_path = Some(transcript.to_string_lossy().into_owned());
        save_session(&session, &self.work_root).expect("save session");
        transcript
    }

    pub(super) fn add_subagent(&self, session_uuid: &str, file_name: &str, text: &str) -> PathBuf {
        let dir = self
            .tmp
            .path()
            .join("claude")
            .join(session_uuid)
            .join("subagents");
        fs::create_dir_all(&dir).expect("subagents dir");
        let path = dir.join(file_name);
        fs::write(&path, text).expect("subagent file");
        path
    }

    pub(super) fn add_codex_thread(&self, stage_id: &str, thread: &str) {
        let dir = seed_invocation(&self.work_root, stage_id, false);
        EventLog::open(&dir)
            .unwrap()
            .append(NativeEvent::ThreadStarted {
                thread_id: thread.to_owned(),
            })
            .unwrap();
    }

    /// An agy invocation of `stage_id`; `session` is recorded as its ACP
    /// session id when given. Returns the invocation directory.
    pub(super) fn add_agy_invocation(&self, stage_id: &str, session: Option<&str>) -> PathBuf {
        let manifest = NativeManifest {
            v: 1,
            stage_id: stage_id.into(),
            unit_id: "docs-pass".into(),
            invocation_id: "inv-fedcba9876543210fedcba9876543210".into(),
            owner_session_id: "session-1".into(),
            workspace_root: self.work_root.clone(),
            brief_path: self.work_root.join("brief.md"),
            brief_sha256: hex::encode(sha2::Sha256::digest(b"brief")),
            model: "gemini-helium".into(),
            effort: "high".into(),
            deadline_secs: NATIVE_DEADLINE_SECS,
            created_at: Utc::now(),
            provider: Provider::Agy,
            subagents: false,
            subagents_off: None,
        };
        let dir = create_invocation(&self.work_root, &manifest, b"brief").expect("agy invocation");
        if let Some(session) = session {
            EventLog::open(&dir)
                .expect("open journal")
                .append(NativeEvent::ThreadStarted {
                    thread_id: session.to_owned(),
                })
                .expect("append ThreadStarted");
        }
        dir
    }

    /// Writes the rollout of `thread` below the Codex sessions root.
    pub(super) fn add_rollout(&self, thread: &str, text: &str) -> PathBuf {
        let day = self.codex_sessions().join("2026/09/04");
        fs::create_dir_all(&day).expect("rollout day");
        let path = day.join(format!("rollout-2026-09-04T12-00-00-{thread}.jsonl"));
        fs::write(&path, text).expect("write rollout");
        path
    }

    pub(super) fn codex_sessions(&self) -> PathBuf {
        self.tmp.path().join("codex-sessions")
    }

    /// `<work_root>/tokens`, mode 0700.
    pub(super) fn tokens_dir(&self) -> PathBuf {
        let dir = self.work_root.join("tokens");
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&dir)
            .expect("tokens dir");
        dir
    }

    pub(super) fn try_scan(&self, now: i64) -> anyhow::Result<TokenFlow> {
        scan_pass(&self.work_root, Some(&self.codex_sessions()), now)
    }

    pub(super) fn scan(&self, now: i64) -> TokenFlow {
        self.try_scan(now).expect("scan_pass")
    }
}

pub(super) fn stage<'a>(flow: &'a TokenFlow, stage_id: &str) -> &'a StageFlow {
    flow.stages
        .iter()
        .find(|stage| stage.stage_id == stage_id)
        .unwrap_or_else(|| panic!("stage {stage_id} missing from {flow:?}"))
}

pub(super) fn agents_of(stage: &StageFlow, kind: AgentKind) -> Vec<&AgentFlow> {
    stage
        .agents
        .iter()
        .filter(|agent| agent.kind == kind)
        .collect()
}
