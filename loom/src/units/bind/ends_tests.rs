use std::fs;
use std::os::unix::fs::symlink;
use std::time::SystemTime;

use serde_json::json;
use tempfile::tempdir;

use super::*;
use crate::fs::stage_store::create_stage;
use crate::models::stage::{Stage, StageStatus};
use crate::subagent_lifecycle::claude_running::tests::{append_stop, write_start};
use crate::subagent_lifecycle::replay;

const STAGE: &str = "stage-a";
const SESSION: &str = "loom-session-a";
const PARENT: &str = "parent-uuid-a";
const AGENT: &str = "a1";

fn at(seconds: i64) -> DateTime<Utc> {
    let base: DateTime<Utc> = "2026-12-06T10:00:00Z".parse().unwrap();
    base + Duration::seconds(seconds)
}

fn started_worker(root: &Path) -> StartedWorker {
    let path = root
        .join(PARENT)
        .join("subagents")
        .join(format!("agent-{AGENT}.jsonl"));
    StartedWorker {
        agent_type: "worker".into(),
        agent_id: AGENT.into(),
        parent_session_id: PARENT.into(),
        started: at(0),
        transcript: Some(path),
    }
}

fn write_transcript(root: &Path, body: &str) -> StartedWorker {
    let worker = started_worker(root);
    let path = worker.transcript.as_deref().unwrap();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
    worker
}

fn prompt(content: Value) -> Value {
    json!({"type": "user", "message": {"content": content}})
}

fn api_error(text: &str) -> Value {
    json!({
        "type": "assistant",
        "isApiErrorMessage": true,
        "message": {"content": [{"type": "text", "text": text}]}
    })
}

#[test]
fn the_first_user_row_is_the_prompt() {
    let root = tempdir().unwrap();
    let first = prompt(json!("  line one \r\nline two"));
    let second = prompt(json!("later prompt"));
    let worker = write_transcript(root.path(), &format!("{first}\n{second}\n"));
    assert_eq!(prompt_first_line(&worker).as_deref(), Some("  line one \r"));
}

#[test]
fn a_prompt_behind_forwarded_rows_is_found() {
    let root = tempdir().unwrap();
    let attachment = json!({
        "type": "attachment",
        "attachment": {
            "type": "queued_command",
            "prompt": "Read the signal file and execute the stage.",
            "origin": {"kind": "unclassified"},
            "isMeta": true,
            "forwardedIntent": {"lineage": "l1", "source": "unattributed"}
        },
        "isSidechain": true,
        "agentId": AGENT
    });
    let mut body = format!("{attachment}\n").repeat(9);
    body.push_str(&format!("{}\n", prompt(json!("unit prompt\nline two"))));
    let worker = write_transcript(root.path(), &body);
    assert_eq!(prompt_first_line(&worker).as_deref(), Some("unit prompt"));
}

#[test]
fn a_content_list_is_read() {
    let root = tempdir().unwrap();
    let row = prompt(json!([{"type": "text", "text": "line one\nline two"}]));
    let worker = write_transcript(root.path(), &format!("{row}\n"));
    assert_eq!(prompt_first_line(&worker).as_deref(), Some("line one"));
}

#[test]
fn invalid_rows_cannot_be_skipped_to_find_a_prompt() {
    let root = tempdir().unwrap();
    let invalid_user = prompt(json!([
        {"type": "tool_result"},
        {"type": "text", "text": "not the prompt"}
    ]));
    let later_user = prompt(json!("later prompt"));
    for bad_row in ["{broken json".to_owned(), invalid_user.to_string()] {
        let worker = write_transcript(root.path(), &format!("{bad_row}\n{later_user}\n"));
        assert_eq!(prompt_first_line(&worker), None);
    }
}

#[test]
fn a_prompt_row_beyond_the_cap_is_none() {
    let root = tempdir().unwrap();
    let attachment = json!({"type": "attachment", "prompt": "x".repeat(1024)});
    let mut body = format!("{attachment}\n").repeat(300);
    body.push_str(&format!("{}\n", prompt(json!("late prompt"))));
    let worker = write_transcript(root.path(), &body);
    assert_eq!(prompt_first_line(&worker), None);

    let long_row = prompt(json!("x".repeat(300 * 1024)));
    let worker = write_transcript(root.path(), &format!("{long_row}\n"));
    assert_eq!(prompt_first_line(&worker), None);
}

#[test]
fn a_row_still_being_written_is_none() {
    let root = tempdir().unwrap();
    let worker = write_transcript(root.path(), &prompt(json!("line one")).to_string());
    assert_eq!(prompt_first_line(&worker), None);
}

#[test]
fn a_symlinked_transcript_is_never_read() {
    let root = tempdir().unwrap();
    let worker = started_worker(root.path());
    let path = worker.transcript.as_deref().unwrap();
    let target = root.path().join("target.jsonl");
    fs::write(&target, format!("{}\n", prompt(json!("the wrong file")))).unwrap();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    symlink(target, path).unwrap();
    assert_eq!(prompt_first_line(&worker), None);
}

#[test]
fn a_transcript_path_of_another_agent_is_never_read() {
    let root = tempdir().unwrap();
    let mut worker = write_transcript(root.path(), &format!("{}\n", prompt(json!("line one"))));
    worker.agent_id = "a2".into();
    assert_eq!(prompt_first_line(&worker), None);
}

#[test]
fn a_handback_has_returned() {
    let root = tempdir().unwrap();
    let row = json!({
        "type": "assistant",
        "message": {"content": [{
            "type": "tool_use",
            "id": "handback-1",
            "name": "SubagentHandback",
            "input": {"message": "finished"}
        }]}
    });
    let worker = write_transcript(root.path(), &format!("{row}\n"));
    let index = LifecycleIndex::default();
    assert_eq!(
        worker_end(&index, root.path(), STAGE, SESSION, &worker, at(1)),
        Some(ClaudeEnd::Returned)
    );
}

#[test]
fn a_recorded_stop_without_a_handback_has_returned() {
    let root = tempdir().unwrap();
    let work = root.path();
    create_stage(
        &Stage {
            status: StageStatus::Executing,
            id: STAGE.into(),
            session: Some(SESSION.into()),
            ..Stage::new(STAGE.into(), None)
        },
        work,
    )
    .unwrap();
    write_start(work, STAGE, SESSION, PARENT, AGENT, at(0)).unwrap();
    append_stop(work, STAGE, SESSION, PARENT, AGENT, at(1)).unwrap();
    let worker = started_worker(&work.canonicalize().unwrap().join("claude-project"));
    let index = replay(work).unwrap();
    assert_eq!(
        worker_end(&index, work, STAGE, SESSION, &worker, at(2)),
        Some(ClaudeEnd::Returned)
    );
}

#[test]
fn a_worker_that_ended_on_an_api_error_has_failed() {
    let row = api_error("API Error: 529 overloaded");
    assert_eq!(
        recorded_end(WorkerOutcome::Succeeded, Some(&row)),
        Some(ClaudeEnd::Failed(
            "ended on an API error: API Error: 529 overloaded".into()
        ))
    );
}

#[test]
fn an_api_error_code_is_used_when_no_text_is_present() {
    let row = json!({"type": "assistant", "isApiErrorMessage": true, "error": "server_error"});
    assert_eq!(
        recorded_end(WorkerOutcome::Succeeded, Some(&row)),
        Some(ClaudeEnd::Failed(
            "ended on an API error: server_error".into()
        ))
    );
}

#[test]
fn api_error_text_is_flattened_and_capped_by_character() {
    let text = format!("first\n\t{}", "é".repeat(300));
    let row = json!({
        "type": "assistant",
        "isApiErrorMessage": true,
        "message": {"content": [
            {"type": "thinking"},
            {"type": "text", "text": text}
        ]}
    });
    assert_eq!(
        api_error_text(&row),
        Some(format!("first {}", "é".repeat(194)))
    );
}

#[test]
fn an_api_error_the_worker_recovered_from_is_no_failure() {
    let root = tempdir().unwrap();
    let error = api_error("API Error: 529 overloaded");
    let success = json!({"type": "assistant", "message": {"content": "finished"}});
    let worker = write_transcript(root.path(), &format!("{error}\n{success}\n"));
    let last = last_assistant_row(worker.transcript.as_deref().unwrap());
    assert_eq!(last, Some(success));
    assert_eq!(
        recorded_end(WorkerOutcome::Succeeded, last.as_ref()),
        Some(ClaudeEnd::Returned)
    );
}

#[test]
fn the_last_assistant_row_of_a_long_transcript_is_found() {
    let root = tempdir().unwrap();
    let attachment = json!({"type": "attachment", "prompt": "x".repeat(1024)});
    let mut body = format!("{attachment}\n").repeat(600);
    let error = api_error("API Error: 529 overloaded");
    body.push_str(&format!(
        "{error}\n{{not json}}\n{{\"type\":\"assistant\"}}"
    ));
    let worker = write_transcript(root.path(), &body);
    assert_eq!(
        last_assistant_row(worker.transcript.as_deref().unwrap()),
        Some(error)
    );
}

#[test]
fn a_silent_worker_with_no_evidence_has_failed() {
    let root = tempdir().unwrap();
    let worker = write_transcript(root.path(), "{\"type\":\"assistant\"}\n");
    let file = File::options()
        .write(true)
        .open(worker.transcript.as_deref().unwrap())
        .unwrap();
    file.set_modified(SystemTime::from(worker.started)).unwrap();
    let index = LifecycleIndex::default();
    assert_eq!(
        worker_end(&index, root.path(), STAGE, SESSION, &worker, at(1801)),
        Some(ClaudeEnd::Failed(
            "no stop, no handback and no transcript growth for 1800 s".into()
        ))
    );
    assert_eq!(
        worker_end(&index, root.path(), STAGE, SESSION, &worker, at(1799)),
        None
    );

    file.set_modified(SystemTime::from(at(10))).unwrap();
    assert_eq!(
        worker_end(&index, root.path(), STAGE, SESSION, &worker, at(1801)),
        None
    );
}

#[test]
fn a_running_worker_has_not_ended() {
    let root = tempdir().unwrap();
    let worker = started_worker(root.path());
    let index = LifecycleIndex::default();
    assert_eq!(
        worker_end(&index, root.path(), STAGE, SESSION, &worker, at(1)),
        None
    );
}

#[test]
fn a_symlinked_transcript_shows_no_growth() {
    let root = tempdir().unwrap();
    let worker = started_worker(root.path());
    let path = worker.transcript.as_deref().unwrap();
    let target = root.path().join("target.jsonl");
    fs::write(&target, "{}\n").unwrap();
    File::options()
        .write(true)
        .open(&target)
        .unwrap()
        .set_modified(SystemTime::from(at(1800)))
        .unwrap();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    symlink(target, path).unwrap();
    let index = LifecycleIndex::default();
    let end = worker_end(&index, root.path(), STAGE, SESSION, &worker, at(1801));
    assert!(matches!(end, Some(ClaudeEnd::Failed(_))), "{end:?}");
    assert_eq!(
        worker_end(&index, root.path(), STAGE, SESSION, &worker, at(1799)),
        None
    );
}
