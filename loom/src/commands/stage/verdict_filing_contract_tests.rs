//! Contracts for `loom stage verdict --wait` against a recorded relayed filing:
//! a filing still in flight is waited for, and a refused one is reported once,
//! ending with the command that files it again.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use chrono::Utc;
use serde_json::json;
use tempfile::TempDir;

use super::verdict_wait::{record_filing, run_wait, WaitOutcome, WaitRequest};
use crate::fs::inbox::{append_ledger, write_entry, LedgerOutcome, LedgerRecord};
use crate::fs::session_files::save_session;
use crate::fs::stage_store::create_stage;
use crate::models::session::{Session, SessionStatus, SessionType};
use crate::models::stage::{Stage, StageStatus};
use crate::relay::{new_request_id, AgentRole, InboxEntry, RequestKind};

const SID: &str = "session-filing-contract";

/// A work dir holding stage `s1`, `Executing` and naming session `SID`, with
/// no dispute, a running Stage session record for `SID` with no worker
/// started, and the session's existing scratch directory.
fn fixture() -> (TempDir, PathBuf, PathBuf) {
    let tmp = TempDir::new().unwrap();
    let work = tmp.path().join("work");
    std::fs::create_dir_all(work.join("stages")).unwrap();
    let stage = Stage {
        id: "s1".to_string(),
        name: "S1".to_string(),
        status: StageStatus::Executing,
        session: Some(SID.to_string()),
        ..Stage::default()
    };
    create_stage(&stage, &work).unwrap();
    let session = Session {
        id: SID.to_string(),
        stage_id: Some("s1".to_string()),
        status: SessionStatus::Running,
        session_type: SessionType::Stage,
        ..Session::new()
    };
    save_session(&session, &work).unwrap();
    let scratch = tmp.path().join("scratch").join(SID);
    std::fs::create_dir_all(&scratch).unwrap();
    std::fs::set_permissions(
        &scratch,
        std::os::unix::fs::PermissionsExt::from_mode(0o700),
    )
    .unwrap();
    (tmp, work, scratch)
}

fn request<'a>(work: &'a Path, scratch: &'a Path) -> WaitRequest<'a> {
    WaitRequest {
        work_dir: work,
        scratch_dir: scratch,
        stage_id: "s1",
        session_id: SID,
        timeout: Duration::from_secs(600),
    }
}

/// Run the wait with a clock that jumps past the deadline on every reading,
/// so the call never really sleeps.
fn wait_to_the_deadline(work: &Path, scratch: &Path) -> WaitOutcome {
    let start = Instant::now();
    let mut ticks = 0u32;
    let mut now = || {
        ticks += 1;
        start + Duration::from_secs(700 * u64::from(ticks))
    };
    let mut sleep = |_: Duration| {};
    run_wait(&request(work, scratch), &mut now, &mut sleep).unwrap()
}

fn outcome_text(outcome: &WaitOutcome) -> &str {
    match outcome {
        WaitOutcome::Resumed(text)
        | WaitOutcome::Pending(text)
        | WaitOutcome::Busy(text)
        | WaitOutcome::Retired(text)
        | WaitOutcome::Refused(text) => text,
    }
}

#[test]
fn wait_holds_for_a_filing_in_flight() {
    let (_tmp, work, scratch) = fixture();
    let id = new_request_id();
    let command = "loom stage dispute-contract s1 --contract c1 --reason r";
    record_filing(&scratch, "s1", SID, &id, command).unwrap();
    let entry = InboxEntry {
        v: 1,
        id: id.clone(),
        kind: RequestKind::FileDispute,
        relayed_at: Utc::now(),
        session_id: SID.to_string(),
        stage_id: "s1".to_string(),
        agent: AgentRole::Main,
        tool_use_id: None,
        payload: json!({}),
    };
    write_entry(&work, &entry).unwrap();

    let outcome = wait_to_the_deadline(&work, &scratch);

    assert!(
        matches!(outcome, WaitOutcome::Pending(_)),
        "a filing in flight must be waited for, got {outcome:?}"
    );
}

#[test]
fn refused_filing_ends_with_its_command() {
    let (_tmp, work, scratch) = fixture();
    let id = new_request_id();
    let command = "loom stage dispute-contract s --contract c1 --reason \"frozen copy is stale\"";
    record_filing(&scratch, "s1", SID, &id, command).unwrap();
    let refused = LedgerRecord {
        id: id.clone(),
        kind: RequestKind::FileDispute,
        state: None,
        outcome: Some(LedgerOutcome::Refused),
        reason: Some("frozen file changed".to_string()),
        at: Utc::now(),
    };
    append_ledger(&work, SID, &refused).unwrap();

    let first = wait_to_the_deadline(&work, &scratch);

    let WaitOutcome::Refused(text) = &first else {
        panic!("expected a refusal naming the filing, got {first:?}");
    };
    assert!(text.contains("frozen file changed"), "{text}");
    assert_eq!(text.trim_end().lines().last(), Some(command), "{text}");

    let second = wait_to_the_deadline(&work, &scratch);
    let text = outcome_text(&second);
    assert!(
        !text.contains(&id[..8]),
        "the filing is reported again:\n{text}"
    );
    assert!(
        !text.contains(command),
        "the command is reported again:\n{text}"
    );
}
