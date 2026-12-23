use chrono::{DateTime, Utc};

use super::{answer, QueueAnswer};
use crate::models::stage::units::Lane;
use crate::units::queue::{
    QueueEntry, StartRefusal, UnitKind, UnitQueue, UnitState, Verdict, QUEUE_VERSION,
    REFUSED_GRACE_SECS,
};

const STAGE_ID: &str = "orders-api";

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
        v: QUEUE_VERSION,
        stage_id: STAGE_ID.to_owned(),
        unscoped_review_queued,
        drained_at: None,
        units,
    }
}

fn waiting_after(id: &str, after: &[&str]) -> QueueEntry {
    QueueEntry {
        after: after.iter().map(|s| (*s).to_owned()).collect(),
        ..entry(id, UnitKind::Implement, UnitState::Waiting, None)
    }
}

#[test]
fn admitted_units_come_first() {
    let exhausted = entry(
        "w2",
        UnitKind::Implement,
        UnitState::Ended,
        Some(Verdict::Exhausted),
    );
    let queue = queue_of(vec![exhausted], false);
    let lines = vec!["- w1: subagent_type \"loom-software-developer\"".to_owned()];

    assert_eq!(
        answer(&queue, lines.clone(), time(0)),
        Some(QueueAnswer::Admitted(lines))
    );
}

#[test]
fn a_moving_queue_has_no_answer() {
    let started = queue_of(
        vec![entry("w1", UnitKind::Implement, UnitState::Started, None)],
        false,
    );
    assert_eq!(answer(&started, Vec::new(), time(0)), None);

    let unconfirmed = queue_of(
        vec![entry(
            "w1",
            UnitKind::Implement,
            UnitState::Ended,
            Some(Verdict::Unconfirmed),
        )],
        false,
    );
    assert_eq!(answer(&unconfirmed, Vec::new(), time(0)), None);
}

#[test]
fn every_writer_passed_and_reviews_done_is_drained() {
    let queue = queue_of(
        vec![
            entry(
                "w1",
                UnitKind::Implement,
                UnitState::Ended,
                Some(Verdict::Passed),
            ),
            entry(
                "r1",
                UnitKind::Review,
                UnitState::Ended,
                Some(Verdict::Passed),
            ),
        ],
        true,
    );
    assert_eq!(
        answer(&queue, Vec::new(), time(0)),
        Some(QueueAnswer::Drained)
    );
}

#[test]
fn no_drain_before_the_unscoped_review_is_queued() {
    let queue = queue_of(
        vec![entry(
            "w1",
            UnitKind::Implement,
            UnitState::Ended,
            Some(Verdict::Passed),
        )],
        false,
    );
    assert_eq!(answer(&queue, Vec::new(), time(0)), None);
}

#[test]
fn an_open_review_holds_the_drain() {
    let queue = queue_of(
        vec![
            entry(
                "w1",
                UnitKind::Implement,
                UnitState::Ended,
                Some(Verdict::Passed),
            ),
            entry("r1", UnitKind::Review, UnitState::Started, None),
        ],
        true,
    );
    assert_eq!(answer(&queue, Vec::new(), time(0)), None);
}

#[test]
fn an_exhausted_unit_asks_for_a_decision() {
    let w2 = QueueEntry {
        lane: Lane::Opus,
        attempt: 3,
        ..entry(
            "w2",
            UnitKind::Implement,
            UnitState::Ended,
            Some(Verdict::Exhausted),
        )
    };
    let queue = queue_of(vec![w2], false);
    assert_eq!(
        answer(&queue, Vec::new(), time(0)),
        Some(QueueAnswer::Decide(vec![
            "- w2: exhausted after attempt 3 on lane opus".to_owned(),
        ]))
    );
}

#[test]
fn a_dependent_does_not_hide_the_decision() {
    let cases = [
        (
            entry(
                "w1",
                UnitKind::Implement,
                UnitState::Ended,
                Some(Verdict::Exhausted),
            ),
            "- w1: exhausted",
        ),
        (
            entry(
                "w1",
                UnitKind::Implement,
                UnitState::Ended,
                Some(Verdict::Undecided),
            ),
            "- w1: undecided",
        ),
        (
            QueueEntry {
                held: true,
                ..entry("w1", UnitKind::Implement, UnitState::Waiting, None)
            },
            "- w1: held by the stage-start check",
        ),
    ];
    for (w1, expected_prefix) in cases {
        let queue = queue_of(
            vec![
                w1,
                waiting_after("w2", &["w1"]),
                waiting_after("w3", &["w2"]),
            ],
            false,
        );
        let Some(QueueAnswer::Decide(lines)) = answer(&queue, Vec::new(), time(0)) else {
            panic!("expected Decide for {expected_prefix}");
        };
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].starts_with(expected_prefix), "{lines:?}");
    }
}

#[test]
fn an_undecided_unit_asks_for_a_decision_and_names_its_outputs() {
    let w3 = entry(
        "w3",
        UnitKind::Implement,
        UnitState::Ended,
        Some(Verdict::Undecided),
    );
    let queue = queue_of(vec![w3], true);
    let answer = answer(&queue, Vec::new(), time(0));
    assert_ne!(answer, Some(QueueAnswer::Drained));
    let Some(QueueAnswer::Decide(lines)) = answer else {
        panic!("expected Decide, got {answer:?}");
    };
    assert_eq!(lines.len(), 1);
    assert!(lines[0].contains("w3: undecided"), "{lines:?}");
    assert!(
        lines[0].contains("units/orders-api/checks/w3-1.json"),
        "{lines:?}"
    );
}

#[test]
fn a_unit_that_cannot_start_asks_for_a_decision() {
    let w1 = QueueEntry {
        refused: Some(StartRefusal {
            since: time(0),
            text: "brief not\nfound".to_owned(),
        }),
        ..entry("w1", UnitKind::Implement, UnitState::Waiting, None)
    };
    let queue = queue_of(vec![w1], false);

    assert_eq!(
        answer(&queue, Vec::new(), time(REFUSED_GRACE_SECS - 1)),
        None
    );
    assert_eq!(answer(&queue, Vec::new(), time(REFUSED_GRACE_SECS)), None);
    assert_eq!(
        answer(&queue, Vec::new(), time(REFUSED_GRACE_SECS + 1)),
        Some(QueueAnswer::Decide(vec![
            "- w1: cannot start: brief not found".to_owned(),
        ]))
    );
}

#[test]
fn a_worker_whose_processes_are_not_proven_stopped_asks_for_a_decision() {
    let w1 = QueueEntry {
        refused: Some(StartRefusal {
            since: time(0),
            text: "processes not\nproven stopped".to_owned(),
        }),
        ..entry("w1", UnitKind::Implement, UnitState::Started, None)
    };
    let queue = queue_of(vec![w1, waiting_after("w2", &["w1"])], false);

    assert_eq!(
        answer(&queue, Vec::new(), time(REFUSED_GRACE_SECS - 1)),
        None
    );
    assert_eq!(
        answer(&queue, Vec::new(), time(REFUSED_GRACE_SECS + 1)),
        Some(QueueAnswer::Decide(vec![
            "- w1: cannot go on: processes not proven stopped".to_owned(),
        ]))
    );
}

#[test]
fn a_passed_unit_is_never_listed_as_held() {
    let passed = QueueEntry {
        held: true,
        ..entry(
            "w1",
            UnitKind::Implement,
            UnitState::Ended,
            Some(Verdict::Passed),
        )
    };
    let exhausted = entry(
        "w2",
        UnitKind::Implement,
        UnitState::Ended,
        Some(Verdict::Exhausted),
    );
    let answer = answer(
        &queue_of(vec![passed, exhausted], true),
        Vec::new(),
        time(0),
    );
    let Some(QueueAnswer::Decide(lines)) = answer else {
        panic!("expected a decision, got {answer:?}");
    };
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("- w2:"), "{lines:?}");
}

#[test]
fn a_held_unit_beside_a_moving_one_waits() {
    let w1 = QueueEntry {
        held: true,
        ..entry("w1", UnitKind::Implement, UnitState::Waiting, None)
    };
    let w2 = entry("w2", UnitKind::Implement, UnitState::Started, None);
    let queue = queue_of(vec![w1, w2], false);
    assert_eq!(answer(&queue, Vec::new(), time(0)), None);
}

#[test]
fn a_dependent_of_a_moving_unit_moves() {
    let w1 = entry("w1", UnitKind::Implement, UnitState::Started, None);
    let queue = queue_of(vec![w1, waiting_after("w2", &["w1"])], false);
    assert_eq!(answer(&queue, Vec::new(), time(0)), None);
}

#[test]
fn a_cycle_never_moves() {
    let w3 = entry(
        "w3",
        UnitKind::Implement,
        UnitState::Ended,
        Some(Verdict::Exhausted),
    );
    let queue = queue_of(
        vec![
            waiting_after("w1", &["w2"]),
            waiting_after("w2", &["w1"]),
            w3,
        ],
        false,
    );
    assert_eq!(
        answer(&queue, Vec::new(), time(0)),
        Some(QueueAnswer::Decide(vec![
            "- w3: exhausted after attempt 1 on lane haiku".to_owned(),
        ]))
    );
}

#[test]
fn decide_lines_are_in_id_order_and_unknown_deps_never_move() {
    let w3 = QueueEntry {
        held: true,
        ..entry("w3", UnitKind::Implement, UnitState::Waiting, None)
    };
    let w1 = entry(
        "w1",
        UnitKind::Implement,
        UnitState::Ended,
        Some(Verdict::Exhausted),
    );
    let queue = queue_of(vec![w3, waiting_after("w2", &["missing"]), w1], false);
    assert_eq!(
        answer(&queue, Vec::new(), time(0)),
        Some(QueueAnswer::Decide(vec![
            "- w1: exhausted after attempt 1 on lane haiku".to_owned(),
            "- w3: held by the stage-start check".to_owned(),
        ]))
    );
}
