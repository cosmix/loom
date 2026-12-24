use super::*;
use crate::models::stage::units::{RiskClass, UnitFacts, UnitSpec};
use crate::native_worker::model::{NativeManifest, Provider, NATIVE_DEADLINE_SECS};
use crate::units::decide::fill::entry_for;
use crate::units::lane::Starts;
use chrono::Duration;

/// An entry on `lane`; only luna needs a mechanical unit to stay on its lane.
fn entry(lane: Lane) -> QueueEntry {
    entry_for(
        &UnitSpec {
            id: "a".into(),
            owns: vec!["a".into()],
            creates: Vec::new(),
            changes: Vec::new(),
            brief: "brief".into(),
            after: Vec::new(),
            lane,
            effort: None,
            facts: UnitFacts {
                mechanical: lane == Lane::CodexLuna,
                risk: RiskClass::None,
                ..UnitFacts::default()
            },
            check: Vec::new(),
            why: String::new(),
        },
        &Default::default(),
    )
}

/// A released, terminal invocation with `outcome`.
fn ended(outcome: Outcome) -> NativeUnitState {
    let manifest = NativeManifest {
        provider: Provider::Codex,
        v: 1,
        stage_id: "stage".into(),
        unit_id: "unit".into(),
        invocation_id: "inv-00000000000000000000000000000001".into(),
        owner_session_id: "session".into(),
        workspace_root: "/workspace".into(),
        brief_path: "/workspace/brief".into(),
        brief_sha256: "hash".into(),
        model: "model".into(),
        effort: "high".into(),
        deadline_secs: NATIVE_DEADLINE_SECS,
        created_at: Utc::now(),
        subagents: false,
        subagents_off: None,
    };
    let mut state = crate::native_worker::index::fold(manifest, &[]);
    state.phase = Phase::Terminal;
    state.ownership = Ownership::Released;
    state.outcome = Some(outcome);
    state
}

fn assert_rung_up(lane: Lane) {
    let mut e = entry(lane);
    let next = lane::rung_up(lane).expect("a rung above");
    assert_eq!(next.provider(), lane.provider(), "{lane:?}");
    let decision = escalation(&e, None);
    assert_eq!(decision, Escalation::RungUp(next), "{lane:?}");
    escalate(
        &mut e,
        decision,
        Some("evidence".into()),
        Utc::now(),
        &Default::default(),
    );
    assert_eq!((e.state, e.attempt, e.lane), (UnitState::Waiting, 2, next));
    let (agent_type, model) = match lane::spec(next).starts {
        Starts::Agent { agent_type, model } => (Some(agent_type), model),
        Starts::Model { id } => (None, id),
    };
    assert_eq!(e.agent_type.as_deref(), agent_type, "{lane:?}");
    assert_eq!(e.model.as_deref(), Some(model), "{lane:?}");
    assert_eq!(e.effort.as_deref(), Some(lane::effort(next, e.mechanical)));
    assert_eq!(e.attempts.len(), 1);
    assert_eq!(e.attempts[0].end, AttemptEnd::OwnFailure);
    assert_eq!(e.attempts[0].evidence.as_deref(), Some("evidence"));
}

#[test]
fn an_own_failure_climbs_one_rung_on_each_ladder() {
    for lane in [
        Lane::Haiku,
        Lane::Sonnet,
        Lane::CodexLuna,
        Lane::CodexTerra,
        Lane::CodexSol,
        Lane::AgyHelium,
        Lane::AgyNeon,
    ] {
        assert_rung_up(lane);
    }
}

#[test]
fn a_top_rung_failure_becomes_the_exception() {
    for lane in [Lane::Opus, Lane::CodexAstra, Lane::AgyCarbon] {
        let mut e = entry(lane);
        assert_eq!(escalation(&e, None), Escalation::Exception, "{lane:?}");
        escalate(
            &mut e,
            Escalation::Exception,
            None,
            Utc::now(),
            &Default::default(),
        );
        assert_eq!(e.kind, UnitKind::Lead);
        assert_eq!(e.state, UnitState::Waiting);
        assert_eq!(e.lane, Lane::Opus);
        assert_eq!(
            e.agent_type.as_deref(),
            Some("loom-senior-software-engineer")
        );
        assert_eq!(e.model.as_deref(), Some("opus"));
        assert_eq!(e.effort.as_deref(), Some("high"));
    }
}

#[test]
fn a_conflict_becomes_a_lead_entry_naming_both_units() {
    let mut e = entry(Lane::Haiku);
    let decision = escalation(&e, Some(("b".into(), vec!["a".into(), "b".into()])));
    assert!(matches!(&decision, Escalation::Conflict { other, .. } if other == "b"));
    escalate(&mut e, decision, None, Utc::now(), &Default::default());
    assert_eq!(e.kind, UnitKind::Lead);
    assert_eq!(e.owns, ["a", "b"]);
    assert_eq!(e.agent_type.as_deref(), Some("loom-lead-engineer"));
    assert_eq!(e.effort.as_deref(), Some("medium"));
}

#[test]
fn a_review_that_fails_is_requeued_twice_and_then_passes() {
    let mut e = entry(Lane::Sonnet);
    e.kind = UnitKind::Review;
    let failed = WorkerEnd::OwnFailure("failed".into());
    let lost = WorkerEnd::Requeue(AttemptEnd::Lost, "lost".into());
    let now = Utc::now();
    for (end, expected) in [
        (failed.clone(), Settled::Requeued),
        (lost, Settled::Requeued),
        (failed, Settled::Passed),
    ] {
        assert_eq!(settle(&mut e, end, None, now), expected);
    }
    assert_eq!(e.verdict, Some(Verdict::Passed));
    assert_eq!(e.state, UnitState::Ended);
    assert_eq!(e.attempts.len(), 3);
    assert!(e.attempts.iter().all(|r| r.end != AttemptEnd::OwnFailure));
}

#[test]
fn a_failed_lead_is_exhausted() {
    let mut e = entry(Lane::Haiku);
    e.kind = UnitKind::Lead;
    assert_eq!(escalation(&e, None), Escalation::Exhausted);
    escalate(
        &mut e,
        Escalation::Exhausted,
        None,
        Utc::now(),
        &Default::default(),
    );
    assert_eq!(e.state, UnitState::Ended);
    assert_eq!(e.verdict, Some(Verdict::Exhausted));
    assert_eq!(e.attempts.len(), 1);
}

#[test]
fn a_failed_fix_on_sonnet_climbs_to_opus() {
    let mut e = entry(Lane::Sonnet);
    e.kind = UnitKind::Fix;
    let decision = escalation(&e, None);
    assert_eq!(decision, Escalation::RungUp(Lane::Opus));
    escalate(&mut e, decision, None, Utc::now(), &Default::default());
    assert_eq!((e.kind, e.lane), (UnitKind::Fix, Lane::Opus));
}

#[test]
fn a_throttled_attempt_is_queued_on_the_same_rung_twice() {
    let start = Utc::now();
    let now = start + Duration::seconds(10);
    let mut state = ended(Outcome::Failed);
    state.throttle = Some((start + Duration::seconds(5), false));
    let end = native_end(&state, None, Some(start)).unwrap();
    assert!(matches!(end, WorkerEnd::Requeue(AttemptEnd::Throttled, _)));
    assert!(returned(&end));
    let mut e = entry(Lane::CodexTerra);
    for round in [1u8, 2] {
        assert_eq!(settle(&mut e, end.clone(), None, now), Settled::Requeued);
        assert_eq!(e.lane, Lane::CodexTerra);
        assert_eq!(e.attempt, u32::from(round) + 1);
        assert_eq!(e.same_rung_requeues, round);
        assert_eq!(e.attempts.last().unwrap().end, AttemptEnd::Throttled);
    }
    let third = settle(&mut e, end, None, now);
    assert!(matches!(third, Settled::OwnFailure(_)), "{third:?}");
    assert_eq!((e.state, e.lane), (UnitState::Ended, Lane::CodexTerra));
}

#[test]
fn a_retried_throttle_or_an_old_mark_is_an_own_failure() {
    let start = Utc::now();
    for mark in [(start, true), (start - Duration::seconds(1), false)] {
        let mut state = ended(Outcome::Failed);
        state.throttle = Some(mark);
        let end = native_end(&state, None, Some(start));
        assert!(matches!(end, Some(WorkerEnd::OwnFailure(_))), "{end:?}");
    }
}

fn cancel(by: &str) -> CancelRequest {
    CancelRequest {
        reason: "daemon stopped".into(),
        requested_at: Utc::now(),
        by: by.into(),
    }
}

#[test]
fn a_daemon_stop_and_a_lost_supervisor_requeue_and_do_not_count_as_returned() {
    let stopped = native_end(&ended(Outcome::Cancelled), Some(&cancel("daemon")), None);
    let lost = native_end(&ended(Outcome::Unknown), None, None);
    for end in [stopped.unwrap(), lost.unwrap()] {
        assert!(matches!(end, WorkerEnd::Requeue(AttemptEnd::Lost, _)));
        assert!(!returned(&end));
    }
}

#[test]
fn a_session_cancel_is_an_own_failure() {
    let request = cancel("session-lead");
    let end = native_end(&ended(Outcome::Cancelled), Some(&request), None).unwrap();
    assert_eq!(
        end,
        WorkerEnd::OwnFailure("cancelled: daemon stopped".into())
    );
    assert!(returned(&end));
}

#[test]
fn a_held_or_running_invocation_has_not_ended() {
    let mut state = ended(Outcome::Succeeded);
    state.phase = Phase::Running;
    assert_eq!(native_end(&state, None, None), None);
    state.phase = Phase::Terminal;
    state.ownership = Ownership::Held;
    assert_eq!(native_end(&state, None, None), None);
}

#[test]
fn an_end_with_unproven_processes_is_no_end() {
    for outcome in [Outcome::Succeeded, Outcome::Failed] {
        let mut state = ended(outcome);
        state.ownership = Ownership::Unverified;
        assert_eq!(native_end(&state, None, None), None, "{outcome:?}");
        state.ownership = Ownership::Released;
        assert!(native_end(&state, None, None).is_some(), "{outcome:?}");
    }
}

#[test]
fn a_claude_failure_after_a_throttle_row_is_requeued() {
    for claude in [
        ClaudeEnd::Failed("rate limited".into()),
        ClaudeEnd::Cancelled("rate limited".into()),
    ] {
        let end = claude_end(&claude, true);
        assert!(matches!(end, WorkerEnd::Requeue(AttemptEnd::Throttled, _)));
        assert!(returned(&end));
        assert!(matches!(
            claude_end(&claude, false),
            WorkerEnd::OwnFailure(_)
        ));
    }
}

#[test]
fn a_lost_claude_worker_is_requeued() {
    let end = claude_end(&ClaudeEnd::Lost, false);
    assert!(matches!(end, WorkerEnd::Requeue(AttemptEnd::Lost, _)));
    assert!(!returned(&end));
    let mut e = entry(Lane::Sonnet);
    assert_eq!(settle(&mut e, end, None, Utc::now()), Settled::Requeued);
}

#[test]
fn a_success_goes_to_the_check_or_passes() {
    let now = Utc::now();
    let mut checked = entry(Lane::Sonnet);
    checked.check = vec![serde_json::from_str("\"make check\"").unwrap()];
    let settled = settle(&mut checked, WorkerEnd::Succeeded, None, now);
    assert_eq!(settled, Settled::ToCheck);
    assert_eq!(checked.verdict, Some(Verdict::Checking));
    assert!(checked.attempts.is_empty());

    let mut review = entry(Lane::Sonnet);
    review.kind = UnitKind::Review;
    for mut e in [entry(Lane::Sonnet), review] {
        let settled = settle(&mut e, WorkerEnd::Succeeded, None, now);
        assert_eq!(settled, Settled::Passed);
        assert_eq!(e.verdict, Some(Verdict::Passed));
        assert_eq!(e.attempts.len(), 1);
    }
}
