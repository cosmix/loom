//! Contract: a stall kill is held while a Claude subagent of the hung session
//! is still working, read from its growing transcript even after its start
//! row passed the age bound, and let go once that transcript falls silent or
//! when the session started no subagent.

use std::fs;
use std::io::Write;
use std::path::Path;
use std::time::SystemTime;

use chrono::{DateTime, Duration, SecondsFormat, Utc};
use serde_json::json;

use super::governor_tests::assign_stage_session;
use super::recover_hung_tests::{report, ESCALATING_SILENCE_SECS};
use super::tests::{executing_stage, handoff_work_dir, orchestrator_for, recorded_session};
use crate::subagent_lifecycle::claude_running::unpaired_start_bound;

const STAGE: &str = "test-stage";
const PARENT: &str = "parent-uuid-a";
const AGENT: &str = "agent-a";

/// A worker transcript that has not handed back: a user prompt and one
/// assistant turn calling a tool.
const WORKING: &str = concat!(
    r#"{"type":"user","message":{"role":"user","content":"build the parser"}}"#,
    "\n",
    r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"tool_use","id":"toolu_1","name":"Read","input":{"file_path":"src/lib.rs"}}]}}"#,
    "\n",
);

#[derive(Clone, Copy, Debug)]
enum Child {
    GrowingTranscript,
    IdleTranscript,
    NoStart,
}

fn write_transcript(path: &Path, modified: DateTime<Utc>) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, WORKING).unwrap();
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(SystemTime::from(modified)).unwrap();
}

fn write_start(work: &Path, session_id: &str, started: DateTime<Utc>, transcript: &Path) {
    let row = json!({
        "agent_id": AGENT,
        "agent_type": "worker",
        "stage_id": STAGE,
        "parent_session_id": PARENT,
        "loom_session_id": session_id,
        "ts": started.to_rfc3339_opts(SecondsFormat::Millis, true),
        "worker_transcript_path": transcript.to_str().unwrap(),
    });
    let dir = work.join("subagents").join(STAGE);
    fs::create_dir_all(&dir).unwrap();
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("starts.jsonl"))
        .unwrap();
    writeln!(file, "{row}").unwrap();
}

/// Whether the forward facts hold the kill of an escalating stall whose
/// session's only child is `child`.
fn kill_held(child: Child) -> bool {
    let temp = handoff_work_dir();
    let root = temp.path().canonicalize().unwrap();
    let work = root.join(".loom").join("work");
    executing_stage(&work);
    let session = recorded_session(&work);
    assign_stage_session(&work, &session.id);
    let now = Utc::now();
    let bound = unpaired_start_bound(&work, STAGE);
    let started = now - bound - Duration::seconds(60);
    let transcript = root
        .join("claude-project")
        .join(PARENT)
        .join("subagents")
        .join(format!("agent-{AGENT}.jsonl"));
    match child {
        Child::GrowingTranscript => write_transcript(&transcript, now - Duration::seconds(5)),
        Child::IdleTranscript => write_transcript(&transcript, now - bound - Duration::seconds(30)),
        Child::NoStart => {}
    }
    if !matches!(child, Child::NoStart) {
        write_start(&work, &session.id, started, &transcript);
    }
    let mut orchestrator = orchestrator_for(&work, &root);
    let hung = report(&session.id, ESCALATING_SILENCE_SECS);
    let (_, held) = orchestrator.foreground_stall_facts(STAGE, Some(&session), None, &hung, now);
    held
}

#[test]
fn hung_escalation_is_held_by_a_growing_subagent() {
    assert!(
        kill_held(Child::GrowingTranscript),
        "a subagent whose transcript grew a moment ago holds the stall kill"
    );
    assert!(
        !kill_held(Child::IdleTranscript),
        "a subagent silent past the bound must not hold the kill forever"
    );
    assert!(
        !kill_held(Child::NoStart),
        "a session with no subagent has nothing to hold the kill"
    );
}
