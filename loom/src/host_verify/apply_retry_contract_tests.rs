//! Frozen contracts for stage retry-bounds: a freeze job whose application
//! retries are exhausted writes a marker that says the refusal was filed, and
//! a refusal write that keeps failing ends in a marker after five attempts
//! instead of retrying on every tick.

use std::path::{Path, PathBuf};

use chrono::Utc;
use tempfile::TempDir;

use super::apply_retry::apply_record;
use super::store::{load_job_file, save_current, save_job_file};
use super::{new_job_id, JobKind, JobRecord, JobState};
use crate::fs::session_files::save_session;
use crate::fs::stage_store::save_stage;
use crate::models::session::{Session, SessionStatus};
use crate::models::stage::{Stage, StageStatus};
use crate::verify::contracts::refusal::daemon_refusal;
use crate::verify::criteria::CachePolicy;

const STAGE: &str = "stage-a";
const WRITER: &str = "session-a";

/// `<temp>/.loom/work` with stage-a Executing, owned by the running contract
/// writer session-a, and no freeze record.
fn contract_stage() -> (TempDir, PathBuf) {
    let temp = TempDir::new().unwrap();
    let work = temp.path().join(".loom").join("work");
    std::fs::create_dir_all(&work).unwrap();
    let mut writer = Session::new_contract(STAGE);
    writer.id = WRITER.to_string();
    writer.status = SessionStatus::Running;
    save_session(&writer, &work).unwrap();
    let stage = Stage {
        id: STAGE.to_string(),
        name: STAGE.to_string(),
        status: StageStatus::Executing,
        session: Some(WRITER.to_string()),
        ..Stage::default()
    };
    save_stage(&stage, &work).unwrap();
    (temp, work)
}

/// A terminal Passed freeze job of the writer, submission order 1, saved in
/// the stage's job directory with its application retries exhausted.
fn exhausted_freeze(work: &Path) -> JobRecord {
    let now = Utc::now();
    let record = JobRecord {
        id: new_job_id(),
        submission_order: 1,
        stage_id: STAGE.to_string(),
        session_id: WRITER.to_string(),
        kind: JobKind::Freeze,
        head: "a".repeat(40),
        tree_digest: "b".repeat(64),
        cache: CachePolicy::Use,
        criteria: None,
        contracts: true,
        at_base: false,
        state: JobState::Passed,
        requests: vec!["r1".to_string()],
        queued_at: now,
        started_at: Some(now),
        finished_at: Some(now),
        pid: None,
        detail: None,
    };
    save_current(work, &record).unwrap();
    save_job_file(work, STAGE, &record.id, "apply-attempts", b"10").unwrap();
    record
}

fn marker(work: &Path, record: &JobRecord) -> Option<String> {
    load_job_file(work, STAGE, &record.id, "applied")
        .unwrap()
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

#[test]
fn give_up_marker_reports_the_filed_refusal() {
    let (_temp, work) = contract_stage();
    let record = exhausted_freeze(&work);

    apply_record(&work, &record);

    let note = marker(&work, &record).expect("the give-up writes the applied marker");
    assert!(note.starts_with("refused the contract run"), "{note}");
    let refusal = daemon_refusal(&work, STAGE)
        .unwrap()
        .expect("the give-up files a refusal");
    let origin = refusal.job_origin.expect("the refusal names its job");
    assert_eq!(origin.job_id, record.id);
}

#[test]
fn give_up_after_failed_refusal_writes_is_bounded() {
    let (_temp, work) = contract_stage();
    let record = exhausted_freeze(&work);
    // The stage's refusal directory is a regular file, so every refusal
    // write fails.
    let contracts = work.join("contracts");
    std::fs::create_dir_all(&contracts).unwrap();
    std::fs::write(contracts.join(STAGE), "not a directory").unwrap();

    for attempt in 1..=4 {
        apply_record(&work, &record);
        assert_eq!(marker(&work, &record), None, "attempt {attempt}");
    }
    apply_record(&work, &record);
    let note = marker(&work, &record).expect("the fifth failed write ends the retries");
    assert!(note.starts_with("apply failed:"), "{note}");
    assert!(note.contains("refusal could not be recorded"), "{note}");

    apply_record(&work, &record);
    assert_eq!(
        marker(&work, &record),
        Some(note),
        "a marked job is left alone"
    );
}
