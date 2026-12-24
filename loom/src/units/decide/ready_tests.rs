use super::*;
use crate::models::stage::units::{Lane, UnitFacts};
use crate::units::decide::ends::{escalate, settle, Escalation, WorkerEnd};
use crate::units::decide::fill::entry_for;

fn unit(id: &str, owns: &[&str]) -> UnitSpec {
    UnitSpec {
        id: id.into(),
        owns: owns.iter().map(|path| path.to_string()).collect(),
        creates: Vec::new(),
        changes: Vec::new(),
        brief: "brief".into(),
        after: Vec::new(),
        lane: Lane::Haiku,
        effort: None,
        facts: UnitFacts::default(),
        check: Vec::new(),
        why: String::new(),
    }
}

fn entry(id: &str) -> QueueEntry {
    entry_for(&unit(id, &["a"]), &Default::default())
}

fn queue(units: Vec<QueueEntry>) -> UnitQueue {
    UnitQueue {
        v: 1,
        stage_id: "stage".into(),
        unscoped_review_queued: false,
        drained_at: None,
        units,
    }
}

/// `a`, and `b` which runs after it.
fn chain() -> UnitQueue {
    let mut q = queue(vec![entry("a"), entry("b")]);
    q.units[1].after.push("a".into());
    q
}

#[test]
fn twelve_independent_entries_are_all_ready() {
    let q = queue((0..12).map(|i| entry(&format!("u{i}"))).collect());
    assert_eq!(ready_waiting(&q), (0..12).collect::<Vec<_>>());
}

#[test]
fn an_entry_waits_for_its_after_to_pass() {
    let mut q = chain();
    q.units[0].state = UnitState::Started;
    assert!(ready_waiting(&q).is_empty());
    q.units[0].state = UnitState::Ended;
    q.units[0].verdict = Some(Verdict::Checking);
    assert!(ready_waiting(&q).is_empty());
    q.units[0].verdict = Some(Verdict::Passed);
    assert_eq!(ready_waiting(&q), [1]);
}

#[test]
fn a_held_entry_is_not_ready_until_released() {
    let mut q = queue(vec![entry("a")]);
    apply_held(&mut q, &HashSet::from(["a".to_string()]));
    assert!(ready_waiting(&q).is_empty());
    apply_held(&mut q, &HashSet::new());
    assert_eq!(ready_waiting(&q), [0]);
}

#[test]
fn an_exhausted_after_keeps_its_dependants_waiting() {
    let mut q = chain();
    q.units[0].state = UnitState::Ended;
    q.units[0].verdict = Some(Verdict::Exhausted);
    assert!(ready_waiting(&q).is_empty());
    assert!(exhausted_writer(&q));
}

#[test]
fn a_fix_entry_is_never_held() {
    let mut q = queue(vec![entry("a"), entry("b")]);
    q.units[0].kind = UnitKind::Fix;
    q.units[1].kind = UnitKind::Review;
    apply_held(&mut q, &HashSet::from(["a".to_string(), "b".to_string()]));
    assert!(!q.units[0].held);
    assert!(!q.units[1].held);
}

#[test]
fn an_amend_replaces_a_queued_entrys_owns() {
    let mut q = queue(["a", "b", "c", "d", "gone"].map(entry).into());
    q.units[1].state = UnitState::Started;
    q.units[2].kind = UnitKind::Lead;
    q.units[2].owns.push("x".into());
    q.units[3].kind = UnitKind::Review;
    q.units[4].kind = UnitKind::Fix;
    let units = ["a", "b", "c", "d"].map(|id| unit(id, &["b"]));
    apply_owns(&mut q, &units);
    assert_eq!(q.units[0].owns, ["b"]);
    assert_eq!(q.units[1].owns, ["b"]);
    assert_eq!(q.units[2].owns, ["a", "x", "b"]);
    assert_eq!(q.units[3].owns, ["a"]);
    assert_eq!(q.units[4].owns, ["a"]);
}

fn throttled(entry: &mut QueueEntry, at: DateTime<Utc>) {
    let end = WorkerEnd::Requeue(AttemptEnd::Throttled, "throttle".into());
    settle(entry, end, None, at);
}

#[test]
fn a_throttled_retry_waits_60_then_120_seconds() {
    let t = Utc::now();
    let mut retried = entry("a");
    assert_eq!(retry_not_before(&retried), None);
    throttled(&mut retried, t);
    assert_eq!(retry_not_before(&retried), Some(t + Duration::seconds(60)));
    throttled(&mut retried, t);
    assert_eq!(retry_not_before(&retried), Some(t + Duration::seconds(120)));

    let mut lost = entry("b");
    let end = WorkerEnd::Requeue(AttemptEnd::Lost, "lost".into());
    settle(&mut lost, end, None, t);
    assert_eq!(retry_not_before(&lost), None);

    let mut failed = entry("c");
    escalate(
        &mut failed,
        Escalation::RungUp(Lane::Sonnet),
        None,
        t,
        &Default::default(),
    );
    assert_eq!(retry_not_before(&failed), None);
}

#[test]
fn drained_needs_every_writer_passed_and_no_review_out() {
    let mut q = queue(vec![entry("a"), entry("r")]);
    q.units[0].state = UnitState::Ended;
    q.units[0].verdict = Some(Verdict::Passed);
    q.units[1].kind = UnitKind::Review;
    q.units[1].state = UnitState::Ended;
    assert!(!is_drained(&q), "no unscoped review queued");
    q.unscoped_review_queued = true;
    assert!(is_drained(&q));
    for state in [UnitState::Waiting, UnitState::Admitted, UnitState::Started] {
        q.units[1].state = state;
        assert!(!is_drained(&q), "review {state:?}");
    }
    q.units[1].state = UnitState::Ended;
    q.units[0].verdict = Some(Verdict::Checking);
    assert!(!is_drained(&q), "writer not passed");
}

#[test]
fn drained_at_is_set_once_and_cleared() {
    let mut q = queue(vec![entry("a")]);
    q.units[0].verdict = Some(Verdict::Passed);
    q.unscoped_review_queued = true;
    let first = Utc::now();
    note_drained(&mut q, first);
    note_drained(&mut q, first + Duration::seconds(5));
    assert_eq!(q.drained_at, Some(first));
    q.units[0].verdict = None;
    note_drained(&mut q, first + Duration::seconds(10));
    assert_eq!(q.drained_at, None);
}
