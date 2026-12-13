//! The sweep leaves a recorded reviewer alone until it starts again, and
//! `loom hook review-sweep` runs it for the hook environment's session.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::Utc;
use serde_json::json;
use serial_test::serial;
use tempfile::TempDir;

use super::*;
use crate::commands::hook::review_start;
use crate::fs::stage_store::create_stage;
use crate::models::stage::{Stage, StageStatus};
use crate::verify::contracts::test_support::contract_worktree;

const STAGE: &str = "review-stage";
const SESSION: &str = "loom-session-a";
const PARENT: &str = "parent-session";
const AGENT: &str = "a1b2c3";

struct Fixture {
    _temp: TempDir,
    work_dir: PathBuf,
    transcript: PathBuf,
}

/// A v2 stage, the reviewer's start evidence, its start row and a transcript
/// that hands a report back. No stop record exists.
fn fixture() -> Fixture {
    let temp = TempDir::new().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let project = root.join("project");
    contract_worktree(&project, STAGE);
    let work_dir = project.join(".loom").join("work");
    let stage = Stage {
        id: STAGE.to_string(),
        name: STAGE.to_string(),
        worktree: Some(STAGE.to_string()),
        status: StageStatus::Executing,
        session: Some(SESSION.to_string()),
        plan_version: 2,
        ..Stage::default()
    };
    create_stage(&stage, &work_dir).unwrap();
    let transcript = root
        .join("claude")
        .join(PARENT)
        .join("subagents")
        .join(format!("agent-{AGENT}.jsonl"));
    let input = HarvestInput {
        stage_id: STAGE.to_string(),
        session_id: PARENT.to_string(),
        agent_id: AGENT.to_string(),
        transcript_path: transcript.clone(),
    };
    review_start::capture(&work_dir, &input.invocation()).unwrap();
    hand_back(&transcript, "a() lost its body");
    let fx = Fixture {
        _temp: temp,
        work_dir,
        transcript,
    };
    fx.start();
    fx
}

/// A transcript ending in a handback of one finding saying `claim`.
fn hand_back(path: &Path, claim: &str) {
    let report = format!(
        "```loom-review\n{{\"findings\":[{{\"severity\":\"major\",\"file\":\"a.rs\",\"line\":1,\
         \"claim\":\"{claim}\",\"scenario\":\"it fails\",\"rule\":null}}],\
         \"suggestions\":[],\"resolved\":[],\"unresolved\":[]}}\n```\n"
    );
    let call = json!({"type": "assistant", "message": {"content": [{"type": "tool_use",
        "id": "toolu_review", "name": "SubagentHandback", "input": {"message": report}}]}});
    let result = json!({"type": "user", "message": {"content": [{"type": "tool_result",
        "tool_use_id": "toolu_review", "content": "delivered"}]}});
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, format!("{call}\n{result}\n")).unwrap();
}

impl Fixture {
    /// Append a start row for the reviewer, timed now.
    fn start(&self) {
        let row = json!({"agent_id": AGENT, "agent_type": REVIEWER_AGENT_TYPE,
            "stage_id": STAGE, "parent_session_id": PARENT, "loom_session_id": SESSION,
            "ts": Utc::now().to_rfc3339(), "worker_transcript_path": self.transcript});
        let dir = self.work_dir.join("subagents").join(STAGE);
        fs::create_dir_all(&dir).unwrap();
        let ledger = dir.join("starts.jsonl");
        let mut rows = fs::read_to_string(&ledger).unwrap_or_default();
        rows.push_str(&format!("{row}\n"));
        fs::write(ledger, rows).unwrap();
    }

    fn sweep(&self) -> usize {
        sweep_handed_back_reviewers(&self.work_dir, STAGE, SESSION);
        store::load_rounds(&self.work_dir, STAGE).unwrap().len()
    }
}

/// A harvest of the changed report would record a second round, so one round
/// shows the sweep did not reach the harvest or its fingerprint.
#[test]
fn a_recorded_reviewer_is_not_harvested_again_until_it_starts_again() {
    let fx = fixture();
    assert_eq!(fx.sweep(), 1);
    hand_back(&fx.transcript, "b() ignores errors");

    assert_eq!(fx.sweep(), 1, "a recorded reviewer was harvested again");

    fx.start();
    assert_eq!(fx.sweep(), 2, "a woken reviewer's report was not harvested");
}

/// Sets one variable until dropped.
struct EnvGuard(&'static str, Option<OsString>);

impl EnvGuard {
    fn set(name: &'static str, value: impl AsRef<std::ffi::OsStr>) -> Self {
        let previous = std::env::var_os(name);
        std::env::set_var(name, value);
        EnvGuard(name, previous)
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        match &self.1 {
            Some(previous) => std::env::set_var(self.0, previous),
            None => std::env::remove_var(self.0),
        }
    }
}

#[test]
#[serial]
fn the_review_sweep_subcommand_records_the_round_of_the_hook_environment() {
    let fx = fixture();
    let _work = EnvGuard::set("LOOM_WORK_DIR", &fx.work_dir);
    let _stage = EnvGuard::set("LOOM_STAGE_ID", STAGE);
    let _session = EnvGuard::set("LOOM_SESSION_ID", SESSION);

    review_sweep().unwrap();

    assert_eq!(store::load_rounds(&fx.work_dir, STAGE).unwrap().len(), 1);
}
