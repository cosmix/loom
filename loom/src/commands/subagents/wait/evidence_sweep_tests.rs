//! `sweep_reviews`: the round of a reviewer whose stop event never arrived.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::json;
use sha2::{Digest, Sha256};
use tempfile::TempDir;

use super::*;
use crate::commands::subagents::wait::model::WorkerSpec;
use crate::fs::stage_store::create_stage;
use crate::models::stage::{Stage, StageStatus};
use crate::verify::contracts::test_support::contract_worktree;
use crate::verify::review::fingerprint;
use crate::verify::review::store::load_rounds;

const STAGE: &str = "review-stage";
const SESSION: &str = "loom-session-a";
const PARENT: &str = "parent-session";
const AGENT: &str = "a1b2c3";

const REVIEW: &str = "No findings.\n\n```loom-review\n\
    {\"findings\":[],\"suggestions\":[],\"resolved\":[],\"unresolved\":[]}\n```\n";

struct Fixture {
    _temp: TempDir,
    work_dir: PathBuf,
}

/// A v2 stage with a reviewer's start evidence and start row. `handed_back`
/// decides whether its transcript ends in the handback of `REVIEW`.
fn fixture(handed_back: bool) -> Fixture {
    let temp = TempDir::new().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let project = root.join("project");
    let worktree = contract_worktree(&project, STAGE);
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
    write_start_evidence(&work_dir, &worktree);
    let transcript = root
        .join("claude")
        .join(PARENT)
        .join("subagents")
        .join(format!("agent-{AGENT}.jsonl"));
    write_transcript(&transcript, handed_back);
    write_start_row(&work_dir, &transcript);
    Fixture {
        _temp: temp,
        work_dir,
    }
}

/// The record `loom hook review-start` writes; its writer is private to
/// `commands::hook`.
fn write_start_evidence(work_dir: &Path, worktree: &Path) {
    let target = crate::fs::resolve_target_branch_from_config(work_dir, worktree).unwrap();
    let evidence = json!({
        "version": 1,
        "stage_id": STAGE,
        "session_id": PARENT,
        "agent_id": AGENT,
        "fingerprint": fingerprint::compute(worktree, &target).unwrap(),
    });
    let mut hasher = Sha256::new();
    for part in [STAGE, PARENT, AGENT] {
        hasher.update(part.as_bytes());
        hasher.update([0]);
    }
    let dir = work_dir.join("reviews").join(STAGE);
    fs::create_dir_all(&dir).unwrap();
    let name = format!("start-{}.json", hex::encode(hasher.finalize()));
    fs::write(dir.join(name), evidence.to_string()).unwrap();
}

fn write_transcript(path: &Path, handed_back: bool) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut rows = vec![json!({"type": "user", "message": {"content": "review the stage"}})];
    if handed_back {
        rows.push(
            json!({"type": "assistant", "message": {"content": [{"type": "tool_use",
            "id": "toolu_1", "name": "SubagentHandback", "input": {"message": REVIEW}}]}}),
        );
        rows.push(
            json!({"type": "user", "message": {"content": [{"type": "tool_result",
            "tool_use_id": "toolu_1", "content": "delivered"}]}}),
        );
    }
    let body: String = rows.iter().map(|row| format!("{row}\n")).collect();
    fs::write(path, body).unwrap();
}

fn write_start_row(work_dir: &Path, transcript: &Path) {
    let row = json!({
        "stage_id": STAGE,
        "loom_session_id": SESSION,
        "parent_session_id": PARENT,
        "agent_id": AGENT,
        "agent_type": REVIEWER_AGENT_TYPE,
        "ts": "2026-09-14T09:59:00Z",
        "worker_transcript_path": transcript,
    });
    let dir = work_dir.join("subagents").join(STAGE);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("starts.jsonl"), format!("{row}\n")).unwrap();
}

/// A wait bound to one Claude subagent of `agent_type`.
fn identity(agent_type: &str) -> WaitIdentity {
    let worker = BoundWorker {
        worker: WorkerSpec {
            kind: WorkerKind::Claude,
            id: AGENT.to_string(),
        },
        lifecycle_identity: Some(WorkerIdentity::ClaudeSubagent {
            stage_id: STAGE.to_string(),
            loom_session_id: SESSION.to_string(),
            parent_session_id: PARENT.to_string(),
            agent_id: AGENT.to_string(),
            agent_type: agent_type.to_string(),
            transcript_path: PathBuf::from("transcript.jsonl"),
        }),
        native_invocation: None,
        evidence: Vec::new(),
    };
    WaitIdentity {
        canonical_repo: PathBuf::from("repo"),
        canonical_worktree: PathBuf::from("worktree"),
        stage_id: STAGE.to_string(),
        loom_session_id: SESSION.to_string(),
        parent_session_id: PARENT.to_string(),
        workers: vec![worker],
    }
}

/// Sweep for a wait bound to `agent_type` and count the recorded rounds.
fn sweep(fixture: &Fixture, agent_type: &str) -> usize {
    let evidence = LifecycleEvidence {
        work_dir: fixture.work_dir.clone(),
        stall_budget: Duration::from_secs(60),
    };
    evidence.sweep_reviews(&identity(agent_type));
    load_rounds(&fixture.work_dir, STAGE).unwrap().len()
}

#[test]
fn sweep_reviews_records_a_handed_back_reviewer_once() {
    let fixture = fixture(true);

    assert_eq!(sweep(&fixture, REVIEWER_AGENT_TYPE), 1);
    assert_eq!(sweep(&fixture, REVIEWER_AGENT_TYPE), 1);
}

/// The ledger holds a reviewer the sweep would record, so no round shows that
/// no harvest ran.
#[test]
fn sweep_reviews_does_nothing_without_a_reviewer_worker() {
    let fixture = fixture(true);

    assert_eq!(sweep(&fixture, "loom-software-engineer"), 0);
}

#[test]
fn sweep_reviews_ignores_a_reviewer_that_has_not_handed_back() {
    let fixture = fixture(false);

    assert_eq!(sweep(&fixture, REVIEWER_AGENT_TYPE), 0);
}
