//! Contract: a reviewer whose `SubagentStop` was dropped still records its
//! review round once its own transcript, at the path its start row names,
//! records the handback; sweeping again records nothing more.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::{SecondsFormat, Utc};
use serde_json::{json, Value};
use tempfile::TempDir;

use crate::commands::hook::review_harvest::{sweep_handed_back_reviewers, HarvestInput};
use crate::fs::stage_store::create_stage;
use crate::models::stage::{Stage, StageStatus};
use crate::verify::contracts::test_support::contract_worktree;
use crate::verify::review::gate::REVIEWER_AGENT_TYPE;
use crate::verify::review::store::load_rounds;

const STAGE: &str = "review-stage";
const SESSION: &str = "loom-session-a";
const PARENT: &str = "parent-session";
const AGENT: &str = "a1b2c3";
const HANDBACK_ID: &str = "toolu_review_1";

/// `review_harvest_tests::REVIEW`: one finding, one suggestion.
const REVIEW: &str = "One finding.\n\n```loom-review\n\
    {\"findings\":[{\"severity\":\"major\",\"file\":\"a.rs\",\"line\":1,\
    \"claim\":\"a() lost its body\",\"scenario\":\"calling a() does nothing\",\"rule\":null}],\
    \"suggestions\":[{\"file\":\"a.rs\",\"line\":2,\"text\":\"name the\\nhelper\"}],\
    \"resolved\":[],\"unresolved\":[]}\n```\n";

struct Fixture {
    _temp: TempDir,
    work_dir: PathBuf,
}

/// A v2 stage executing under `SESSION`, the reviewer's start evidence, its
/// start row naming its transcript, and a transcript that hands `REVIEW`
/// back. No stop record exists.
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
    crate::commands::hook::review_start::capture(&work_dir, &input.invocation()).unwrap();
    write_handback_transcript(&transcript);
    write_reviewer_start(&work_dir, &transcript);
    Fixture {
        _temp: temp,
        work_dir,
    }
}

fn write_handback_transcript(path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let call = json!({"type": "tool_use", "id": HANDBACK_ID, "name": "SubagentHandback",
        "input": {"message": REVIEW}});
    let result = json!({"type": "tool_result", "tool_use_id": HANDBACK_ID,
        "content": [{"type": "text", "text": "Report delivered to your caller."}]});
    let rows: [Value; 3] = [
        json!({"type": "user", "message": {"role": "user", "content": "review the stage"}}),
        json!({"type": "assistant", "message": {"role": "assistant", "content": [call]}}),
        json!({"type": "user", "message": {"role": "user", "content": [result]}}),
    ];
    let body: String = rows.iter().map(|row| format!("{row}\n")).collect();
    fs::write(path, body).unwrap();
}

fn write_reviewer_start(work_dir: &Path, transcript: &Path) {
    let row = json!({
        "agent_id": AGENT,
        "agent_type": REVIEWER_AGENT_TYPE,
        "stage_id": STAGE,
        "parent_session_id": PARENT,
        "loom_session_id": SESSION,
        "ts": Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true),
        "worker_transcript_path": transcript.to_str().unwrap(),
    });
    let dir = work_dir.join("subagents").join(STAGE);
    fs::create_dir_all(&dir).unwrap();
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("starts.jsonl"))
        .unwrap();
    writeln!(file, "{row}").unwrap();
}

#[test]
fn handed_back_reviewer_without_stop_records_its_round() {
    let fx = fixture();
    assert!(load_rounds(&fx.work_dir, STAGE).unwrap().is_empty());

    sweep_handed_back_reviewers(&fx.work_dir, STAGE, SESSION);
    let rounds = load_rounds(&fx.work_dir, STAGE).unwrap();
    assert_eq!(
        rounds.len(),
        1,
        "a handed-back reviewer whose stop was dropped records its round: {rounds:?}"
    );

    sweep_handed_back_reviewers(&fx.work_dir, STAGE, SESSION);
    let rounds = load_rounds(&fx.work_dir, STAGE).unwrap();
    assert_eq!(
        rounds.len(),
        1,
        "a second sweep records the same report again: {rounds:?}"
    );
}
