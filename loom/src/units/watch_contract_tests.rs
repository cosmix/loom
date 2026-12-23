//! Contracts of stage claude-units; written by its contract writer. Covers the queue's
//! answer to the session (`watch::answer`): no drain before the unscoped review, and an
//! admitted token offered to a replacing session.
use std::path::Path;

use chrono::{DateTime, Utc};
use tempfile::tempdir;

use super::queue::{self, QueueEntry, UnitKind, UnitQueue, UnitState, Verdict};
use super::token::{self, ClaimToken};
use super::watch::{answer, QueueAnswer};
use crate::models::stage::units::Lane;

const STAGE: &str = "orders-api";
const SPAWN_LINE: &str = "- w1: subagent_type \"loom-software-developer\", model \"haiku\", effort \"high\", description \"w1: <a few words>\", prompt first line \"Unit w1, attempt 1, stage orders-api. Your brief: docs/briefs/w1.md. Read it in full before anything else.\"";

fn time(secs: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(1_700_000_000 + secs, 0).unwrap()
}

fn entry(id: &str, kind: UnitKind, state: UnitState, verdict: Option<Verdict>) -> QueueEntry {
    QueueEntry {
        id: id.to_owned(),
        kind,
        lane: Lane::Haiku,
        agent_type: None,
        model: None,
        effort: None,
        brief: format!("docs/briefs/{id}.md"),
        plan_brief: format!("docs/briefs/{id}.md"),
        after: Vec::new(),
        owns: vec![format!("src/{id}.rs")],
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

fn queue_of(units: Vec<QueueEntry>, unscoped_review_queued: bool) -> UnitQueue {
    UnitQueue {
        v: queue::QUEUE_VERSION,
        stage_id: STAGE.to_owned(),
        unscoped_review_queued,
        drained_at: None,
        units,
    }
}

/// Two writer entries, w1 and w2 after w1, both ended and passed.
fn passed_writers() -> Vec<QueueEntry> {
    let w1 = entry(
        "w1",
        UnitKind::Implement,
        UnitState::Ended,
        Some(Verdict::Passed),
    );
    let w2 = QueueEntry {
        after: vec!["w1".to_owned()],
        ..entry(
            "w2",
            UnitKind::Implement,
            UnitState::Ended,
            Some(Verdict::Passed),
        )
    };
    vec![w1, w2]
}

/// One session's turn: reads the stage's admitted lines and its queue, then asks the watch.
fn session_answer(work_dir: &Path) -> Option<QueueAnswer> {
    let lines = token::admitted_lines(work_dir, STAGE, None).unwrap();
    let unit_queue = queue::load(work_dir, STAGE).unwrap().unwrap();
    answer(&unit_queue, lines, time(0))
}

#[test]
fn no_drain_before_the_unscoped_review() {
    let unit_queue = queue_of(passed_writers(), false);
    assert_eq!(
        answer(&unit_queue, Vec::new(), time(0)),
        None,
        "every writer passed but the unscoped review is not queued: the watch must not drain"
    );

    let unit_queue = queue_of(passed_writers(), true);
    assert_eq!(
        answer(&unit_queue, Vec::new(), time(0)),
        Some(QueueAnswer::Drained),
        "every writer passed and the unscoped review is queued: the watch must drain"
    );

    let mut unit_queue = queue_of(passed_writers(), false);
    unit_queue
        .units
        .push(entry("r1", UnitKind::Review, UnitState::Started, None));
    unit_queue.unscoped_review_queued = true;
    assert_eq!(
        answer(&unit_queue, Vec::new(), time(0)),
        None,
        "a review entry is still started: the watch must not drain while the review is out"
    );

    let review = unit_queue.units.last_mut().unwrap();
    review.state = UnitState::Ended;
    review.verdict = Some(Verdict::Passed);
    assert_eq!(
        answer(&unit_queue, Vec::new(), time(0)),
        Some(QueueAnswer::Drained),
        "the review ended passed: the watch must drain"
    );
}

/// Admits w1 in the stage's queue and writes its token; returns the token written.
fn admit_w1(work_dir: &Path) -> ClaimToken {
    let admitted_w1 = QueueEntry {
        agent_type: Some("loom-software-developer".to_owned()),
        model: Some("haiku".to_owned()),
        effort: Some("high".to_owned()),
        ..entry("w1", UnitKind::Implement, UnitState::Admitted, None)
    };
    queue::update(work_dir, STAGE, |unit_queue| {
        unit_queue.units.push(admitted_w1);
        Ok(())
    })
    .unwrap();
    let written = ClaimToken {
        unit_id: "w1".to_owned(),
        attempt: 1,
        kind: UnitKind::Implement,
        agent_type: "loom-software-developer".to_owned(),
        model: Some("haiku".to_owned()),
        effort: Some("high".to_owned()),
        prompt_head: token::prompt_head(STAGE, "w1", 1, "docs/briefs/w1.md"),
        scope: None,
        admitted_at: time(0),
    };
    token::write(work_dir, STAGE, &written).unwrap();
    written
}

/// The admitted lines are exactly w1's spawn line, and two sessions in turn both get it offered.
fn assert_offered_to_both_sessions(work_dir: &Path) {
    let lines = token::admitted_lines(work_dir, STAGE, None).unwrap();
    assert_eq!(
        lines,
        vec![SPAWN_LINE.to_owned()],
        "the admitted lines are not exactly the one spawn line of w1"
    );
    let offered = Some(QueueAnswer::Admitted(vec![SPAWN_LINE.to_owned()]));
    assert_eq!(
        session_answer(work_dir),
        offered,
        "the first session is not offered the admitted spawn line of w1"
    );
    assert_eq!(
        session_answer(work_dir),
        offered,
        "a session replacing the first is not offered the admitted spawn line of w1"
    );
}

/// The raw token file of w1 holds no key that names a session.
fn assert_token_names_no_session(work_dir: &Path) {
    let token_path = token::admitted_dir(work_dir, STAGE)
        .unwrap()
        .join("w1.json");
    let raw = std::fs::read_to_string(&token_path).unwrap();
    let object: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&raw).unwrap();
    let session_keys: Vec<&String> = object
        .keys()
        .filter(|key| key.contains("session"))
        .collect();
    assert!(
        session_keys.is_empty(),
        "the admitted token holds session keys {session_keys:?}: it must not tie the token to a session"
    );
}

/// w1 is claimed once, returns the written token, and its line is no longer offered.
fn assert_claimed_once(work_dir: &Path, written: ClaimToken) {
    assert_eq!(
        token::claim(work_dir, STAGE, "w1").unwrap(),
        Some(written),
        "the first claim of w1 did not return the written token"
    );
    assert_eq!(
        token::claim(work_dir, STAGE, "w1").unwrap(),
        None,
        "a second claim of w1 succeeded: a token must be claimed once"
    );
    assert!(
        token::admitted_lines(work_dir, STAGE, None)
            .unwrap()
            .is_empty(),
        "w1 is claimed but its spawn line is still offered"
    );
}

#[test]
fn an_admitted_token_is_offered_to_a_replacing_session() {
    let work = tempdir().unwrap();
    let work_dir = work.path();
    let written = admit_w1(work_dir);
    assert_offered_to_both_sessions(work_dir);
    assert_token_names_no_session(work_dir);
    assert_claimed_once(work_dir, written);
}
