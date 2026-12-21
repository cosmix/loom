use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde_json::Value;
use tempfile::TempDir;

use super::super::block_line;
use super::{
    decide_dispute, read_marker, write_marker, Awaiting, DisputeStopFacts, MAX_DISPUTE_WAIT_BLOCKS,
};
use crate::fs::safe_fs::safe_open_dirfd;
use crate::fs::session_files::save_session;
use crate::fs::stage_store::create_stage;
use crate::fs::verdict_wait_lease::VerdictWaitLease;
use crate::models::session::{Session, SessionStatus, SessionType};
use crate::models::stage::{Stage, StageStatus};
use crate::orchestrator::monitor::{heartbeat_path, read_heartbeat, write_heartbeat, Heartbeat};

const STAGE_ID: &str = "test-stage";
const SESSION_ID: &str = "test-session";

fn timestamp() -> DateTime<Utc> {
    "2026-11-24T09:12:28.456789Z".parse().unwrap()
}

fn blocking(awaiting: Awaiting) -> DisputeStopFacts {
    DisputeStopFacts {
        awaiting,
        wait_running: false,
        children_quiet: Some(true),
        worked_since_last_block: true,
        blocks_so_far: 0,
    }
}

struct StopFixture {
    work: TempDir,
    scratch: PathBuf,
}

impl StopFixture {
    fn new(status: StageStatus, session: Option<&str>, session_type: SessionType) -> Self {
        let work = TempDir::new().unwrap();
        let scratch = work.path().join(SESSION_ID);
        fs::create_dir(&scratch).unwrap();
        fs::set_permissions(&scratch, fs::Permissions::from_mode(0o700)).unwrap();
        create_stage(
            &Stage {
                id: STAGE_ID.to_owned(),
                status,
                session: session.map(str::to_owned),
                ..Stage::new(STAGE_ID.to_owned(), None)
            },
            work.path(),
        )
        .unwrap();
        save_session(
            &Session {
                id: SESSION_ID.to_owned(),
                stage_id: Some(STAGE_ID.to_owned()),
                status: SessionStatus::Running,
                session_type,
                ..Session::new()
            },
            work.path(),
        )
        .unwrap();
        let mut heartbeat = Heartbeat::new(STAGE_ID.to_owned(), SESSION_ID.to_owned());
        heartbeat.timestamp = timestamp();
        heartbeat.progress_at = Some(heartbeat.timestamp);
        write_heartbeat(work.path(), &heartbeat).unwrap();
        Self { work, scratch }
    }

    fn block(&self) -> Option<String> {
        block_line(self.work.path(), STAGE_ID, SESSION_ID, &self.scratch, 0)
    }

    fn new_heartbeat(&self) {
        let mut heartbeat = read_heartbeat(&heartbeat_path(self.work.path(), STAGE_ID)).unwrap();
        heartbeat.timestamp += chrono::Duration::milliseconds(1);
        write_heartbeat(self.work.path(), &heartbeat).unwrap();
    }
}

fn reason_of(line: Option<String>) -> Option<String> {
    line.map(|line| {
        let decision: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(decision["decision"], "block");
        decision["reason"].as_str().unwrap().to_owned()
    })
}

#[test]
fn each_limit_lets_the_session_stop() {
    let base = blocking(Awaiting::Verdict);
    assert_eq!(
        decide_dispute(
            STAGE_ID,
            &DisputeStopFacts {
                wait_running: true,
                ..base
            }
        ),
        None
    );
    for children_quiet in [Some(false), None] {
        assert_eq!(
            decide_dispute(
                STAGE_ID,
                &DisputeStopFacts {
                    children_quiet,
                    ..base
                }
            ),
            None
        );
    }
    assert_eq!(
        decide_dispute(
            STAGE_ID,
            &DisputeStopFacts {
                worked_since_last_block: false,
                ..base
            }
        ),
        None
    );
    assert_eq!(
        decide_dispute(
            STAGE_ID,
            &DisputeStopFacts {
                blocks_so_far: MAX_DISPUTE_WAIT_BLOCKS,
                ..base
            }
        ),
        None
    );
}

#[test]
fn the_reason_names_the_stage_the_wait_and_what_is_awaited() {
    for (awaiting, expected_what) in [
        (
            Awaiting::Filing,
            "has a dispute filing on its way to the daemon",
        ),
        (
            Awaiting::Verdict,
            "has a dispute the adjudicator has not ruled on",
        ),
        (
            Awaiting::Completion,
            "is held while the daemon runs its completion",
        ),
    ] {
        let reason = decide_dispute(STAGE_ID, &blocking(awaiting)).unwrap();
        assert!(
            reason.contains(&format!("Stage {STAGE_ID} {expected_what}")),
            "{reason}"
        );
        assert!(
            reason.contains(&format!("loom stage verdict {STAGE_ID} --wait 540")),
            "{reason}"
        );
    }
}

#[test]
fn a_needs_adjudication_stage_blocks_once_per_heartbeat_up_to_the_cap() {
    let fixture = StopFixture::new(
        StageStatus::NeedsAdjudication,
        Some(SESSION_ID),
        SessionType::Stage,
    );
    let scratch = safe_open_dirfd(&fixture.scratch).unwrap();

    for expected in 1..=3 {
        let reason = reason_of(fixture.block()).expect("should block");
        assert!(
            reason.contains("loom stage verdict test-stage --wait 540"),
            "{reason}"
        );
        assert_eq!(read_marker(&scratch).unwrap().unwrap().0, expected);
        assert_eq!(fixture.block(), None, "same heartbeat must not block again");
        fixture.new_heartbeat();
    }

    write_marker(&scratch, MAX_DISPUTE_WAIT_BLOCKS, timestamp()).unwrap();
    fixture.new_heartbeat();
    assert_eq!(fixture.block(), None, "at the cap it must not block");
}

#[test]
fn a_running_wait_is_never_blocked() {
    let fixture = StopFixture::new(
        StageStatus::NeedsAdjudication,
        Some(SESSION_ID),
        SessionType::Stage,
    );
    let _lease = VerdictWaitLease::acquire(&fixture.scratch, STAGE_ID, SESSION_ID).unwrap();

    assert_eq!(fixture.block(), None);
}

#[test]
fn a_stage_naming_another_session_uses_neither_decision() {
    for status in [StageStatus::NeedsAdjudication, StageStatus::Executing] {
        let fixture = StopFixture::new(status.clone(), Some("other-session"), SessionType::Stage);
        assert_eq!(fixture.block(), None, "{status}");
    }
}

#[test]
fn an_executing_stage_without_a_filing_in_flight_keeps_the_idle_decision() {
    let fixture = StopFixture::new(StageStatus::Executing, Some(SESSION_ID), SessionType::Stage);

    let reason = reason_of(fixture.block()).expect("idle decision should block");
    assert_eq!(reason, super::super::idle_reason(STAGE_ID));
}
