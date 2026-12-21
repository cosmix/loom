//! Contract: a run that stops without succeeding still refreshes the token
//! flow with a final scan.

use super::*;
use crate::user_config::redirect_user_config;

const STAGE: &str = "test";

/// One assistant line with `cache_write` tokens, as a Claude transcript holds it.
fn transcript_line(cache_write: u64) -> String {
    let at = chrono::Utc::now() - chrono::Duration::seconds(60);
    let line = serde_json::json!({
        "type": "assistant", "timestamp": at.to_rfc3339(), "isSidechain": false,
        "sessionId": "01ed9f4c-608e-4e2c-8edf-05d26adcd4d6",
        "message": {"id": "m1", "model": "claude-opus-5-6", "usage": {
            "input_tokens": 0, "cache_creation_input_tokens": cache_write,
            "cache_read_input_tokens": 0, "output_tokens": 0}}
    });
    format!("{line}\n")
}

/// A work dir with one session of `STAGE` whose transcript holds usage.
fn work_with_transcript(root: &Path) -> WorkDir {
    let work = WorkDir::new(root).unwrap();
    work.initialize().unwrap();
    let transcript = root.join("transcript.jsonl");
    fs::write(&transcript, transcript_line(100)).unwrap();
    let mut session = crate::models::session::Session::new();
    session.stage_id = Some(STAGE.into());
    session.transcript_path = Some(transcript.to_string_lossy().into_owned());
    crate::fs::session_files::save_session(&session, work.root()).unwrap();
    work
}

fn failed_run() -> OrchestratorResult {
    let now = chrono::Utc::now();
    OrchestratorResult {
        completed_stages: vec![],
        failed_stages: vec![STAGE.into()],
        unfinished_stages: vec![],
        needs_handoff: vec![],
        total_sessions_spawned: 1,
        started_at: now,
        completed_at: now,
    }
}

#[test]
fn a_failed_run_writes_a_fresh_token_flow() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let _redirect = redirect_user_config(home.join("config.toml"));
    let work = work_with_transcript(temp.path());
    let flow = work.root().join("tokens").join(crate::tokens::FLOW_FILE);
    assert!(!flow.exists(), "no tracker pass ran yet");

    let outcome = finish_orchestration(&work, &failed_run());

    assert!(matches!(outcome, TerminalOutcome::Incomplete(_)));
    let text = fs::read_to_string(&flow).expect("the final scan wrote flow.json");
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    let stages = json["stages"].as_array().expect("flow.json lists stages");
    assert!(
        stages.iter().any(|stage| stage["stage_id"] == STAGE),
        "flow.json names the stage: {text}"
    );
}
