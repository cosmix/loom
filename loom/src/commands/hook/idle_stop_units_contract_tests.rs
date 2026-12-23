//! Contracts of stage claude-units; written by its contract writer. The Stop rule for
//! admitted units blocks a session's stop at most three times, whatever the heartbeat does.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use tempfile::TempDir;

use super::idle_stop_units::{unit_stop_reason, MAX_UNIT_STOP_BLOCKS};
use crate::fs::safe_fs::safe_open_dirfd;
use crate::fs::session_files::save_session;
use crate::fs::stage_store::create_stage;
use crate::models::session::{Session, SessionStatus, SessionType};
use crate::models::stage::units::Lane;
use crate::models::stage::{Stage, StageStatus};
use crate::orchestrator::monitor::{write_heartbeat, Heartbeat};
use crate::units::queue::{self, QueueEntry, UnitKind, UnitState};
use crate::units::token::{self, ClaimToken};

const STAGE_ID: &str = "s1";
const SESSION_ID: &str = "S";
const UNIT_ID: &str = "w1";
const BRIEF: &str = "docs/briefs/w1.md";

/// A fixed instant, `secs` after the base time.
fn at(secs: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(1_700_000_000 + secs, 0).unwrap()
}

/// Stage `s1` in Executing, owned by session `S`, with that session's Stage record.
fn own_stage(work: &Path) {
    let stage = Stage {
        id: STAGE_ID.to_owned(),
        status: StageStatus::Executing,
        session: Some(SESSION_ID.to_owned()),
        ..Stage::new(STAGE_ID.to_owned(), None)
    };
    create_stage(&stage, work).unwrap();
    let session = Session {
        id: SESSION_ID.to_owned(),
        stage_id: Some(STAGE_ID.to_owned()),
        status: SessionStatus::Running,
        session_type: SessionType::Stage,
        ..Session::new()
    };
    save_session(&session, work).unwrap();
}

/// The session's scratch directory `<work>/S`, mode 0700, empty.
fn scratch_dir(work: &Path) -> PathBuf {
    let scratch = work.join(SESSION_ID);
    fs::create_dir(&scratch).unwrap();
    fs::set_permissions(&scratch, fs::Permissions::from_mode(0o700)).unwrap();
    scratch
}

/// Writes the stage heartbeat for session `S` at the given instant, as progress.
fn beat(work: &Path, when: DateTime<Utc>) {
    let mut heartbeat = Heartbeat::new(STAGE_ID.to_owned(), SESSION_ID.to_owned());
    heartbeat.timestamp = when;
    heartbeat.progress_at = Some(when);
    write_heartbeat(work, &heartbeat).unwrap();
}

/// The queue entry of unit `w1`: an Implement entry on lane Haiku, admitted.
fn w1_entry() -> QueueEntry {
    QueueEntry {
        id: UNIT_ID.to_owned(),
        kind: UnitKind::Implement,
        lane: Lane::Haiku,
        agent_type: Some("loom-software-developer".to_owned()),
        model: Some("haiku".to_owned()),
        effort: Some("high".to_owned()),
        brief: BRIEF.to_owned(),
        plan_brief: BRIEF.to_owned(),
        after: Vec::new(),
        owns: vec!["src/w1.rs".to_owned()],
        check: Vec::new(),
        scope: None,
        mechanical: false,
        open_design: false,
        attempt: 1,
        same_rung_requeues: 0,
        state: UnitState::Admitted,
        held: false,
        ready_since: None,
        refused: None,
        started_at: None,
        worker: None,
        verdict: None,
        attempts: Vec::new(),
    }
}

/// The admitted token of unit `w1`, the same values as its queue entry.
fn w1_token() -> ClaimToken {
    ClaimToken {
        unit_id: UNIT_ID.to_owned(),
        attempt: 1,
        kind: UnitKind::Implement,
        agent_type: "loom-software-developer".to_owned(),
        model: Some("haiku".to_owned()),
        effort: Some("high".to_owned()),
        prompt_head: token::prompt_head(STAGE_ID, UNIT_ID, 1, BRIEF),
        scope: None,
        admitted_at: at(0),
    }
}

/// The spawn line of unit `w1`, written out as the pinned format.
fn w1_spawn_line() -> String {
    let head = token::prompt_head(STAGE_ID, UNIT_ID, 1, BRIEF);
    format!(
        "- w1: subagent_type \"loom-software-developer\", model \"haiku\", effort \"high\", description \"w1: <a few words>\", prompt first line \"{head}\""
    )
}

/// The admitted queue holds only `w1`, and no unit has been claimed.
fn assert_w1_still_admitted(work: &Path) {
    let admitted: Vec<String> = token::admitted(work, STAGE_ID)
        .unwrap()
        .into_iter()
        .map(|t| t.unit_id)
        .collect();
    assert_eq!(
        admitted,
        vec![UNIT_ID.to_owned()],
        "after the stop calls the admitted tokens changed: the rule claims nothing"
    );
    let claimed = token::claimed(work, STAGE_ID).unwrap();
    assert!(
        claimed.is_empty(),
        "after the stop calls {} unit(s) were claimed: the rule claims nothing",
        claimed.len()
    );
}

#[test]
fn admitted_units_block_a_stop_three_times() {
    assert_eq!(
        MAX_UNIT_STOP_BLOCKS, 3,
        "the cap of unit stop blocks is not three"
    );
    let work = TempDir::new().unwrap();
    own_stage(work.path());
    let scratch = scratch_dir(work.path());
    queue::update(work.path(), STAGE_ID, |q| {
        q.units.push(w1_entry());
        Ok(())
    })
    .unwrap();
    token::write(work.path(), STAGE_ID, &w1_token()).unwrap();
    let scratch_fd = safe_open_dirfd(&scratch).unwrap();
    let line = w1_spawn_line();

    for call in 1..=4 {
        beat(work.path(), at(60 * call));
        let reason = unit_stop_reason(work.path(), STAGE_ID, &scratch_fd);
        if call <= 3 {
            let text = reason.unwrap_or_else(|| {
                panic!("call {call}: the stop was not blocked while a unit is admitted")
            });
            assert!(
                text.contains(&line),
                "call {call}: the block text does not hold the spawn line of w1 {line:?}: {text}"
            );
        } else {
            assert_eq!(
                reason, None,
                "call {call}: the stop was blocked a fourth time (the cap is three)"
            );
        }
    }

    assert_w1_still_admitted(work.path());
    assert!(
        !scratch.join(".idle-stop").exists(),
        "after the unit stop calls the idle-stop marker exists: the unit rule must not touch it"
    );
}
