//! Contracts of stage dispatch; written by its contract writer.
//! The model ladders: rung-up on own failure, same-rung retry on throttle,
//! and which codex lanes a unit may enter on.

use chrono::{DateTime, Duration, TimeZone, Utc};

use super::ends::{escalate, escalation, native_end, settle, Settled, WorkerEnd};
use super::fill::entry_for;
use crate::models::stage::units::{Lane, UnitFacts, UnitSpec};
use crate::models::stage::Implementer;
use crate::native_worker::index::fold;
use crate::native_worker::model::{
    NativeManifest, NativeUnitState, Outcome, Ownership, Phase, Provider,
};
use crate::units::lane::{self, Starts};
use crate::units::queue::{AttemptEnd, QueueEntry, UnitKind, UnitState, Worker};

const EVIDENCE: &str = "units/s/evidence/x-1.json";

/// Lanes with a rung above, and the lane an own failure must lead to.
const CLIMBS: [(Lane, Lane); 7] = [
    (Lane::Haiku, Lane::Sonnet),
    (Lane::Sonnet, Lane::Opus),
    (Lane::CodexLuna, Lane::CodexTerra),
    (Lane::CodexTerra, Lane::CodexSol),
    (Lane::CodexSol, Lane::CodexAstra),
    (Lane::AgyHelium, Lane::AgyNeon),
    (Lane::AgyNeon, Lane::AgyCarbon),
];

fn at(seconds: i64) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap() + Duration::seconds(seconds)
}

fn unit(lane: Lane, mechanical: bool) -> UnitSpec {
    UnitSpec {
        id: "x".into(),
        owns: vec!["src/x.rs".into()],
        creates: Vec::new(),
        changes: Vec::new(),
        brief: "doc/plans/briefs/x.md".into(),
        after: Vec::new(),
        lane,
        effort: None,
        facts: UnitFacts {
            mechanical,
            ..UnitFacts::default()
        },
        check: Vec::new(),
        why: String::new(),
    }
}

fn start(entry: &mut QueueEntry) {
    entry.state = UnitState::Started;
    entry.started_at = Some(at(0));
    entry.worker = Some(Worker::Native {
        invocation_id: "inv-1".into(),
    });
}

/// An entry of `lane` whose first attempt has finished, then escalated.
fn failed_and_escalated(lane: Lane) -> QueueEntry {
    let mut entry = entry_for(&unit(lane, lane == Lane::CodexLuna), &Default::default());
    assert_eq!(entry.lane, lane, "{lane:?}: entry lane before the failure");
    start(&mut entry);
    entry.state = UnitState::Ended;
    let next = escalation(&entry, None);
    escalate(
        &mut entry,
        next,
        Some(EVIDENCE.into()),
        at(60),
        &Default::default(),
    );
    entry
}

fn assert_queued_again(entry: &QueueEntry, old: Lane) {
    assert_eq!(entry.state, UnitState::Waiting, "{old:?}: state");
    assert_eq!(entry.attempt, 2, "{old:?}: attempt");
    assert_eq!(entry.worker, None, "{old:?}: worker cleared");
    assert_eq!(entry.started_at, None, "{old:?}: started_at cleared");
    assert_eq!(entry.verdict, None, "{old:?}: verdict cleared");
}

fn assert_one_own_failure(entry: &QueueEntry, old: Lane) {
    assert_eq!(entry.attempts.len(), 1, "{old:?}: one attempt record");
    let record = &entry.attempts[0];
    assert_eq!(record.attempt, 1, "{old:?}: recorded attempt");
    assert_eq!(record.lane, old.as_str(), "{old:?}: recorded lane");
    assert_eq!(record.end, AttemptEnd::OwnFailure, "{old:?}: recorded end");
    assert_eq!(
        record.evidence.as_deref(),
        Some(EVIDENCE),
        "{old:?}: recorded evidence"
    );
}

fn assert_climbed(old: Lane, new: Lane) {
    let entry = failed_and_escalated(old);
    assert_eq!(entry.lane, new, "{old:?}: next rung");
    assert_eq!(entry.lane.provider(), old.provider(), "{old:?}: provider");
    assert_eq!(entry.kind, UnitKind::Implement, "{old:?}: kind");
    let (agent_type, model) = match lane::spec(new).starts {
        Starts::Agent { agent_type, model } => (Some(agent_type), model),
        Starts::Model { id } => (None, id),
    };
    assert_eq!(
        entry.agent_type.as_deref(),
        agent_type,
        "{old:?}: agent type"
    );
    assert_eq!(entry.model.as_deref(), Some(model), "{old:?}: model");
    assert_queued_again(&entry, old);
    assert_one_own_failure(&entry, old);
}

fn assert_exception(old: Lane) {
    let entry = failed_and_escalated(old);
    assert_eq!(entry.kind, UnitKind::Lead, "{old:?}: top rung kind");
    assert_eq!(
        entry.agent_type.as_deref(),
        Some("loom-senior-software-engineer"),
        "{old:?}: exception agent"
    );
    assert_eq!(entry.effort.as_deref(), Some("high"), "{old:?}: effort");
    assert_eq!(
        entry.lane.provider(),
        Implementer::Claude,
        "{old:?}: exception provider"
    );
    assert_eq!(entry.model.as_deref(), Some("opus"), "{old:?}: model");
    assert_queued_again(&entry, old);
    assert_one_own_failure(&entry, old);
}

#[test]
fn own_failure_climbs_one_rung_on_each_ladder() {
    for (old, new) in CLIMBS {
        assert_climbed(old, new);
    }
    for top in [Lane::Opus, Lane::CodexAstra, Lane::AgyCarbon] {
        assert_exception(top);
    }
}

fn manifest() -> NativeManifest {
    NativeManifest {
        v: 1,
        stage_id: "s".into(),
        unit_id: "x".into(),
        invocation_id: "inv-1".into(),
        owner_session_id: "session-1".into(),
        workspace_root: "/home/user/repo".into(),
        brief_path: "/home/user/repo/brief.md".into(),
        brief_sha256: "0".repeat(64),
        model: "m".into(),
        effort: "high".into(),
        deadline_secs: 1500,
        created_at: at(0),
        provider: Provider::Codex,
        subagents: false,
        subagents_off: None,
    }
}

/// A failed, released invocation with a final throttle mark at `mark`.
fn throttled_state(mark: DateTime<Utc>) -> NativeUnitState {
    let mut state = fold(manifest(), &[]);
    state.phase = Phase::Terminal;
    state.ownership = Ownership::Released;
    state.outcome = Some(Outcome::Failed);
    state.outcome_reason = Some("overloaded".into());
    state.throttle = Some((mark, false));
    state
}

fn throttled_end() -> WorkerEnd {
    let end = native_end(&throttled_state(at(10)), None, Some(at(0)));
    match end {
        Some(end @ WorkerEnd::Requeue(AttemptEnd::Throttled, _)) => end,
        other => panic!("throttle after the start: expected a throttled requeue, got {other:?}"),
    }
}

fn assert_native_end_preconditions() {
    for ownership in [Ownership::Held, Ownership::Unverified] {
        let mut state = throttled_state(at(10));
        state.ownership = ownership;
        assert_eq!(
            native_end(&state, None, Some(at(0))),
            None,
            "ownership {ownership:?}: no end before release"
        );
    }
    let mut running = throttled_state(at(10));
    running.phase = Phase::Running;
    assert_eq!(
        native_end(&running, None, Some(at(0))),
        None,
        "phase Running: no end before terminal"
    );
    let early = native_end(&throttled_state(at(-10)), None, Some(at(0)));
    assert!(
        matches!(early, Some(WorkerEnd::OwnFailure(_))),
        "throttle before the start: expected an own failure, got {early:?}"
    );
}

/// One throttled round on codex terra that must stay on the rung.
fn assert_requeued(entry: &mut QueueEntry, end: WorkerEnd, round: u8) {
    start(entry);
    let settled = settle(entry, end, None, at(20));
    assert_eq!(settled, Settled::Requeued, "round {round}: settled");
    assert_eq!(entry.state, UnitState::Waiting, "round {round}: state");
    assert_eq!(entry.lane, Lane::CodexTerra, "round {round}: lane");
    assert_eq!(entry.same_rung_requeues, round, "round {round}: requeues");
    assert_eq!(
        entry.attempt,
        u32::from(round) + 1,
        "round {round}: attempt"
    );
    assert_eq!(
        entry.attempts.last().map(|record| record.end),
        Some(AttemptEnd::Throttled),
        "round {round}: recorded end"
    );
}

#[test]
fn throttled_attempt_is_queued_on_the_same_rung() {
    let end = throttled_end();
    assert_native_end_preconditions();
    let mut entry = entry_for(&unit(Lane::CodexTerra, false), &Default::default());
    for round in [1, 2] {
        assert_requeued(&mut entry, end.clone(), round);
    }
    start(&mut entry);
    let third = settle(&mut entry, end, None, at(20));
    assert!(
        matches!(third, Settled::OwnFailure(_)),
        "third throttle: expected an own failure, got {third:?}"
    );
    assert_eq!(entry.lane, Lane::CodexTerra, "third throttle: lane");
}

fn assert_luna_entry(mechanical: bool, expected: Lane) {
    let entry = entry_for(&unit(Lane::CodexLuna, mechanical), &Default::default());
    assert_eq!(entry.lane, expected, "mechanical {mechanical}: lane");
    let Starts::Model { id } = lane::spec(expected).starts else {
        panic!("mechanical {mechanical}: {expected:?} must start a native model");
    };
    assert_eq!(
        entry.model.as_deref(),
        Some(id),
        "mechanical {mechanical}: model"
    );
}

#[test]
fn codex_luna_only_for_a_mechanical_unit_and_astra_never_an_entry_lane() {
    assert_luna_entry(false, Lane::CodexTerra);
    assert_eq!(
        entry_for(&unit(Lane::CodexLuna, false), &Default::default())
            .effort
            .as_deref(),
        Some("high"),
        "mechanical false: effort"
    );
    assert_luna_entry(true, Lane::CodexLuna);
    for from in Lane::ALL {
        for mechanical in [false, true] {
            let to = lane::entry_lane(from, Implementer::Codex, mechanical);
            assert_ne!(
                to,
                Lane::CodexAstra,
                "from {from:?}, mechanical {mechanical}: astra as entry lane"
            );
            assert!(
                mechanical || to != Lane::CodexLuna,
                "from {from:?}: luna for a unit that is not mechanical"
            );
        }
    }
}
