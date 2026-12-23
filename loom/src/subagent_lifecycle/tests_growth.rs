//! Rows a transcript gains after its worker's stop was recorded.

use super::*;

const HANDBACK: &str = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"hb","name":"SubagentHandback","input":{"message":"done"}}]}}"#;
const DELIVERED: &str = r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"hb","content":"Report delivered to your caller."}]}}"#;
const FAILED: &str = r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"hb","is_error":true,"content":"not delivered"}]}}"#;
const TOOL_CALL: &str = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t2","name":"Bash","input":{}}]}}"#;
const NOTIFICATION: &str =
    r#"{"type":"user","isMeta":true,"message":{"content":"<task-notification>"}}"#;
const END_TURN: &str =
    r#"{"type":"assistant","message":{"content":[{"type":"text","text":"done"}]}}"#;
const BOOKKEEPING: &str = r#"{"type":"system","subtype":"turn_duration"}"#;

fn lines(rows: &[&str]) -> String {
    rows.iter().map(|row| format!("{row}\n")).collect()
}

/// The outcome of a stop recorded when the transcript held `at_stop`, once
/// the transcript holds `now`.
fn outcome(at_stop: &[&str], now: &str) -> Result<WorkerOutcome> {
    let fixture = Fixture::new("growth")?;
    fs::write(&fixture.worker, lines(at_stop))?;
    fixture.write_start("worker-a", "review")?;
    let starts = crate::provider_data::ledger::StartedAgentTypeIndex::load(Some(&fixture.work));
    let payload = serde_json::json!({
        "session_id": PARENT,
        "agent_id": "worker-a",
        "agent_type": "review",
        "transcript_path": fixture.parent.display().to_string(),
        "agent_transcript_path": fixture.worker.display().to_string(),
    });
    let env = crate::subagent_lifecycle::ClaudeEnvironment {
        work_dir: &fixture.work,
        stage_id: STAGE,
        loom_session_id: LOOM_SESSION,
        observed_at: "2026-09-13T10:00:01Z".parse()?,
    };
    let active = crate::subagent_lifecycle::ActiveStageSession {
        stage_id: STAGE,
        loom_session_id: LOOM_SESSION,
    };
    let record =
        crate::subagent_lifecycle::validate_subagent_stop(&payload, &env, &starts, &active)?;
    append_locked(&fixture.work, &record)?;
    fs::write(&fixture.worker, now)?;
    Ok(replay(&fixture.work)?.outcome(&record.identity))
}

fn assert_unknown(at_stop: &[&str], now: &str) -> Result<()> {
    let outcome = outcome(at_stop, now)?;
    assert!(matches!(outcome, WorkerOutcome::Unknown(_)), "{now}");
    Ok(())
}

#[test]
fn transcript_growth_invalidates_stop_terminality() -> Result<()> {
    let first = r#"{"message":"first"}"#;
    assert_unknown(&[first], &lines(&[first, r#"{"message":"later"}"#]))
}

#[test]
fn rows_that_close_the_handback_keep_the_stop() -> Result<()> {
    for later in [
        vec![DELIVERED],
        vec![DELIVERED, BOOKKEEPING],
        vec![DELIVERED, END_TURN],
    ] {
        let now = [vec![TOOL_CALL, HANDBACK], later].concat();
        let outcome = outcome(&[TOOL_CALL, HANDBACK], &lines(&now))?;
        assert_eq!(outcome, WorkerOutcome::Succeeded, "{now:?}");
    }
    Ok(())
}

#[test]
fn a_worker_put_back_to_work_after_its_handback_is_not_done() -> Result<()> {
    for later in [
        vec![FAILED],
        vec![DELIVERED, TOOL_CALL],
        vec![DELIVERED, NOTIFICATION],
    ] {
        let now = [vec![HANDBACK], later].concat();
        assert_unknown(&[HANDBACK], &lines(&now))?;
    }
    Ok(())
}

#[test]
fn only_bookkeeping_may_follow_a_stop_without_a_handback() -> Result<()> {
    assert_eq!(
        outcome(&[END_TURN], &lines(&[END_TURN, BOOKKEEPING]))?,
        WorkerOutcome::Succeeded
    );
    assert_unknown(&[END_TURN], &lines(&[END_TURN, END_TURN]))?;
    assert_unknown(&[END_TURN], &lines(&[END_TURN, NOTIFICATION]))
}

#[test]
fn a_rewritten_or_torn_transcript_does_not_prove_a_stop() -> Result<()> {
    let altered = HANDBACK.replace("done", "gone");
    assert_unknown(&[HANDBACK], &lines(&[&altered, DELIVERED]))?;
    assert_unknown(&[TOOL_CALL, HANDBACK], &lines(&[HANDBACK]))?;
    assert_unknown(&[HANDBACK], &format!("{HANDBACK}\n{DELIVERED}"))
}
