//! Which unit queues hold a silent session, and which need it replaced.

use std::fs;

use chrono::Duration;
use tempfile::TempDir;

use super::*;
use crate::models::stage::units::Lane;
use crate::units::queue::{StartRefusal, UnitKind, REFUSED_GRACE_SECS};
use crate::units::token::ClaimToken;

const STAGE: &str = "orders-api";

pub(crate) fn entry(id: &str, state: UnitState, verdict: Option<Verdict>) -> QueueEntry {
    QueueEntry {
        id: id.to_owned(),
        kind: UnitKind::Implement,
        lane: Lane::Haiku,
        agent_type: Some("loom-software-developer".to_owned()),
        model: Some("haiku".to_owned()),
        effort: Some("high".to_owned()),
        brief: format!("docs/briefs/{id}.md"),
        plan_brief: format!("docs/briefs/{id}.md"),
        after: Vec::new(),
        owns: vec![format!("src/{id}.py")],
        check: Vec::new(),
        scope: None,
        mechanical: false,
        open_design: false,
        attempt: 1,
        same_rung_requeues: 0,
        state,
        held: false,
        ready_since: None,
        refused: None,
        started_at: None,
        worker: None,
        verdict,
        attempts: Vec::new(),
    }
}

/// Makes `units` the stage's whole queue.
pub(crate) fn write_queue(work_dir: &Path, stage_id: &str, units: Vec<QueueEntry>) {
    queue::update(work_dir, stage_id, |queue| {
        queue.units = units;
        Ok(())
    })
    .unwrap();
}

/// Writes the admitted token of a unit no spawn has claimed.
pub(crate) fn admit(work_dir: &Path, stage_id: &str, unit_id: &str) {
    let token = ClaimToken {
        unit_id: unit_id.to_owned(),
        attempt: 1,
        kind: UnitKind::Implement,
        agent_type: "loom-software-developer".to_owned(),
        model: Some("haiku".to_owned()),
        effort: Some("high".to_owned()),
        prompt_head: token::prompt_head(stage_id, unit_id, 1, "docs/b.md"),
        scope: None,
        admitted_at: Utc::now(),
    };
    token::write(work_dir, stage_id, &token).unwrap();
}

fn ended(verdict: Verdict) -> QueueEntry {
    entry("w1", UnitState::Ended, Some(verdict))
}

/// A unit that has everything but room.
fn ready(now: DateTime<Utc>) -> QueueEntry {
    QueueEntry {
        ready_since: Some(now - Duration::seconds(900)),
        ..entry("w1", UnitState::Waiting, None)
    }
}

fn refused(now: DateTime<Utc>, secs_ago: i64) -> QueueEntry {
    QueueEntry {
        refused: Some(StartRefusal {
            since: now - Duration::seconds(secs_ago),
            text: "no lane".to_owned(),
        }),
        ..ready(now)
    }
}

/// Whether a stage whose queue holds `units` and no token holds its session.
fn holds(units: Vec<QueueEntry>, now: DateTime<Utc>) -> bool {
    let work = TempDir::new().unwrap();
    write_queue(work.path(), STAGE, units);
    queue_holds_session(work.path(), STAGE, now)
}

#[test]
fn a_running_check_holds_the_session() {
    let now = Utc::now();
    assert!(holds(vec![ended(Verdict::Checking)], now));
    assert!(holds(vec![ended(Verdict::Unconfirmed)], now));
}

#[test]
fn a_unit_waiting_for_room_holds_the_session() {
    let now = Utc::now();
    assert!(holds(vec![ready(now)], now));
    assert!(holds(vec![refused(now, REFUSED_GRACE_SECS - 1)], now));

    let not_ready = entry("w2", UnitState::Waiting, None);
    assert!(!holds(vec![not_ready.clone()], now));
    let behind_a_check = QueueEntry {
        after: vec!["w1".to_owned()],
        ..not_ready
    };
    assert!(
        holds(vec![ended(Verdict::Checking), behind_a_check], now),
        "the entry it waits for moves"
    );
}

#[test]
fn an_admitted_unclaimed_unit_does_not_hold_it() {
    let work = TempDir::new().unwrap();
    let units = vec![
        ended(Verdict::Checking),
        entry("w2", UnitState::Admitted, None),
    ];
    write_queue(work.path(), STAGE, units);
    assert!(queue_holds_session(work.path(), STAGE, Utc::now()));

    admit(work.path(), STAGE, "w2");
    assert!(!queue_holds_session(work.path(), STAGE, Utc::now()));
}

#[test]
fn a_queue_that_needs_its_session_does_not_hold_it() {
    let now = Utc::now();
    let held = QueueEntry {
        held: true,
        ..ready(now)
    };
    let standing = [
        ("exhausted", ended(Verdict::Exhausted)),
        ("undecided", ended(Verdict::Undecided)),
        ("held", held),
        ("refused", refused(now, REFUSED_GRACE_SECS + 1)),
        ("drained", ended(Verdict::Passed)),
    ];
    for (name, unit) in standing {
        assert!(!holds(vec![unit], now), "{name}");
    }
}

#[test]
fn a_stage_without_a_queue_and_an_unreadable_queue_hold_nothing() {
    let work = TempDir::new().unwrap();
    let now = Utc::now();
    assert!(!queue_holds_session(work.path(), STAGE, now), "no queue");

    write_queue(work.path(), STAGE, vec![ended(Verdict::Checking)]);
    assert!(queue_holds_session(work.path(), STAGE, now));

    let admitted = token::admitted_dir(work.path(), STAGE).unwrap();
    fs::create_dir(&admitted).unwrap();
    fs::write(admitted.join("w2.json"), "{").unwrap();
    assert!(!queue_holds_session(work.path(), STAGE, now), "bad token");

    fs::remove_dir_all(&admitted).unwrap();
    let queue_file = queue::stage_dir(work.path(), STAGE)
        .unwrap()
        .join("queue.json");
    fs::write(queue_file, "{").unwrap();
    assert!(!queue_holds_session(work.path(), STAGE, now), "bad queue");
}
