//! Contract for the idle-stop hook of a session that waits on its dispute: a stage in
//! `NeedsAdjudication` with an unanswered dispute holds the session with the verdict wait
//! command, once per heartbeat.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use serde_json::Value;
use tempfile::TempDir;

use super::idle_stop::block_line;
use crate::fs::session_files::save_session;
use crate::fs::stage_store::create_stage;
use crate::models::dispute::{request_file, DisputeKind, DisputeRequest};
use crate::models::session::{Session, SessionStatus, SessionType};
use crate::models::stage::{Stage, StageStatus};
use crate::orchestrator::monitor::{write_heartbeat, Heartbeat};

const STAGE_ID: &str = "s1";
const SESSION_ID: &str = "S";

/// A published dispute request with no verdict beside it.
fn publish_open_dispute(work: &Path) {
    let disputes_root = work.join("disputes");
    fs::create_dir_all(disputes_root.join(STAGE_ID).join("1")).unwrap();
    let request = DisputeRequest {
        id: 1,
        stage_id: STAGE_ID.to_string(),
        kind: DisputeKind::criterion(Default::default(), vec![0]),
        reason: "criterion impossible".to_string(),
        evidence_commit: None,
        failure_output: None,
        fix_attempts_at_dispute: 1,
        created_at: chrono::Utc::now(),
    };
    let yaml = crate::yaml::to_string(&request).unwrap();
    fs::write(
        request_file(&disputes_root, STAGE_ID, 1),
        format!("---\n{yaml}---\n\n# Dispute {STAGE_ID}/1\n"),
    )
    .unwrap();
}

/// Stage `s1` under adjudication naming session `S`, its Stage session record, a heartbeat
/// for both, and an empty scratch directory.
fn adjudicating_work_dir() -> (TempDir, std::path::PathBuf) {
    let work = TempDir::new().unwrap();
    let scratch = work.path().join(SESSION_ID);
    fs::create_dir(&scratch).unwrap();
    fs::set_permissions(&scratch, fs::Permissions::from_mode(0o700)).unwrap();
    let stage = Stage {
        id: STAGE_ID.to_owned(),
        status: StageStatus::NeedsAdjudication,
        session: Some(SESSION_ID.to_owned()),
        ..Stage::new(STAGE_ID.to_owned(), None)
    };
    create_stage(&stage, work.path()).unwrap();
    let session = Session {
        id: SESSION_ID.to_owned(),
        stage_id: Some(STAGE_ID.to_owned()),
        status: SessionStatus::Running,
        session_type: SessionType::Stage,
        ..Session::new()
    };
    save_session(&session, work.path()).unwrap();
    let mut heartbeat = Heartbeat::new(STAGE_ID.to_owned(), SESSION_ID.to_owned());
    heartbeat.timestamp = chrono::Utc::now();
    heartbeat.progress_at = Some(heartbeat.timestamp);
    write_heartbeat(work.path(), &heartbeat).unwrap();
    publish_open_dispute(work.path());
    (work, scratch)
}

#[test]
fn stop_hook_holds_a_session_with_an_open_dispute() {
    let (work, scratch) = adjudicating_work_dir();

    let line = block_line(work.path(), STAGE_ID, SESSION_ID, &scratch, 0)
        .expect("a session with an open dispute was let stop");
    let answer: Value = serde_json::from_str(&line).expect("the stop answer is JSON");
    assert_eq!(
        answer["decision"], "block",
        "the stop was not blocked: {line}"
    );
    let reason = answer["reason"].as_str().expect("the block has a reason");
    assert!(
        reason.contains("loom stage verdict s1 --wait 540"),
        "the reason does not name the verdict wait: {reason}"
    );

    assert_eq!(
        block_line(work.path(), STAGE_ID, SESSION_ID, &scratch, 0),
        None,
        "the same heartbeat was blocked a second time"
    );
}
