//! Queue tests: the pure verdict over in-memory states, and `advance_queues` /
//! `cancel_queued` over records in a temp work dir. Nothing here spawns.

use crate::native_worker::model::Provider;
use std::path::PathBuf;

use chrono::{DateTime, Utc};

use super::*;
use crate::native_worker::ids::mint_invocation_id;
use crate::native_worker::index::{fold, unit_state};
use crate::native_worker::model::{CancelRequest, NativeManifest, Predecessor};
use crate::native_worker::store::{
    create_invocation, create_queued_invocation, read_events, write_cancel,
};

const STAGE: &str = "chain-unit";

fn manifest(unit: &str, created_at: DateTime<Utc>) -> NativeManifest {
    NativeManifest {
        provider: Provider::Codex,
        v: 1,
        stage_id: STAGE.to_string(),
        unit_id: unit.to_string(),
        invocation_id: mint_invocation_id().expect("id"),
        owner_session_id: "session-lead".to_string(),
        workspace_root: PathBuf::from("/workspace"),
        brief_path: PathBuf::from("/workspace/brief.md"),
        brief_sha256: crate::utils::sha256_hex(b"brief"),
        model: "gpt-6.1-terra".to_string(),
        effort: "high".to_string(),
        deadline_secs: 1500,
        created_at,
    }
}

fn predecessor(state: &NativeUnitState) -> Predecessor {
    Predecessor {
        provider: state.manifest.provider,
        unit_id: state.manifest.unit_id.clone(),
        invocation_id: state.manifest.invocation_id.clone(),
    }
}

/// An in-memory state of `unit` in `phase`, ended `outcome` with `ownership`.
fn mem(
    unit: &str,
    phase: Phase,
    outcome: Option<Outcome>,
    ownership: Ownership,
) -> NativeUnitState {
    let mut state = fold(manifest(unit, Utc::now()), &[]);
    state.phase = phase;
    state.outcome = outcome;
    state.outcome_reason = outcome.map(|_| "deadline expired".to_string());
    state.ownership = ownership;
    state
}

fn queued_after(preds: &[&NativeUnitState]) -> NativeUnitState {
    let mut state = mem("succ", Phase::Queued, None, Ownership::Held);
    state.after = preds.iter().map(|p| predecessor(p)).collect();
    state
}

fn done(outcome: Outcome, ownership: Ownership) -> NativeUnitState {
    mem("pred", Phase::Terminal, Some(outcome), ownership)
}

#[test]
fn verdict_ready_only_when_every_predecessor_succeeded_and_released() {
    let a = done(Outcome::Succeeded, Ownership::Released);
    let b = done(Outcome::Succeeded, Ownership::Released);
    let unit = queued_after(&[&a, &b]);
    assert_eq!(verdict(&unit, &[a.clone(), b]), Verdict::Ready);
    let running = mem("run", Phase::Running, None, Ownership::Held);
    let unit = queued_after(&[&a, &running]);
    assert_eq!(verdict(&unit, &[a, running]), Verdict::Wait);
}

#[test]
fn verdict_waits_for_a_held_success() {
    let a = done(Outcome::Succeeded, Ownership::Held);
    let unit = queued_after(&[&a]);
    assert_eq!(verdict(&unit, &[a]), Verdict::Wait);
}

#[test]
fn verdict_cancels_naming_a_timed_out_predecessor() {
    let a = done(Outcome::TimedOut, Ownership::Released);
    let unit = queued_after(&[&a]);
    let expected = format!(
        "predecessor codex:pred ({}) ended timed_out: deadline expired",
        a.manifest.invocation_id
    );
    assert_eq!(verdict(&unit, &[a]), Verdict::Cancel(expected));
}

#[test]
fn verdict_cancels_on_every_other_ending() {
    for outcome in [Outcome::Failed, Outcome::Cancelled, Outcome::Unknown] {
        let a = done(outcome, Ownership::Released);
        let unit = queued_after(&[&a]);
        let Verdict::Cancel(reason) = verdict(&unit, &[a]) else {
            panic!("{outcome:?} did not cancel");
        };
        assert!(
            reason.contains(&format!("ended {}", outcome.label())),
            "{reason}"
        );
    }
    let a = done(Outcome::Succeeded, Ownership::Unverified);
    let unit = queued_after(&[&a]);
    let expected = format!(
        "predecessor codex:pred ({}) succeeded but its processes were not proven stopped",
        a.manifest.invocation_id
    );
    assert_eq!(verdict(&unit, &[a]), Verdict::Cancel(expected));
}

#[test]
fn verdict_cancels_on_a_missing_predecessor_and_names_the_first_offender() {
    let gone = done(Outcome::Succeeded, Ownership::Released);
    let failed = done(Outcome::Failed, Ownership::Released);
    let unit = queued_after(&[&gone, &failed]);
    let expected = format!(
        "predecessor codex:pred ({}) has no record in this stage",
        gone.manifest.invocation_id
    );
    assert_eq!(verdict(&unit, &[failed]), Verdict::Cancel(expected));
}

struct Fx {
    _tmp: tempfile::TempDir,
    work: PathBuf,
}

fn fx() -> Fx {
    let tmp = tempfile::TempDir::new().expect("temp dir");
    let work = tmp.path().join("work");
    std::fs::create_dir_all(&work).expect("work dir");
    Fx { _tmp: tmp, work }
}

impl Fx {
    fn record(&self, unit: &str, age_secs: i64) -> (Predecessor, PathBuf) {
        let manifest = manifest(unit, Utc::now() - chrono::Duration::seconds(age_secs));
        let dir = create_invocation(&self.work, &manifest, b"brief").expect("record");
        let pred = Predecessor {
            provider: Provider::Codex,
            unit_id: unit.to_string(),
            invocation_id: manifest.invocation_id,
        };
        (pred, dir)
    }

    fn settled(&self, unit: &str, outcome: Outcome) -> Predecessor {
        let (pred, dir) = self.record(unit, 120);
        settle(&dir, outcome);
        pred
    }

    fn queued(&self, unit: &str, age_secs: i64, after: &[Predecessor]) -> PathBuf {
        let manifest = manifest(unit, Utc::now() - chrono::Duration::seconds(age_secs));
        create_queued_invocation(&self.work, &manifest, b"brief", after).expect("queued")
    }

    fn state(&self, unit: &str) -> NativeUnitState {
        unit_state(&self.work, STAGE, unit)
            .expect("state")
            .expect("record")
    }
}

fn settle(dir: &std::path::Path, outcome: Outcome) {
    let mut log = EventLog::open(dir).expect("log");
    let reason = "done".to_string();
    log.append(NativeEvent::Terminal { outcome, reason })
        .expect("terminal");
    let by = "supervisor".to_string();
    log.append(NativeEvent::OwnershipReleased { by })
        .expect("release");
}

fn dequeued(dir: &std::path::Path) -> usize {
    read_events(dir)
        .expect("events")
        .iter()
        .filter(|record| record.event == NativeEvent::Dequeued)
        .count()
}

#[test]
fn ready_unit_waits_for_a_slot_and_starts_oldest_first() {
    let fx = fx();
    let active: Vec<_> = (0..MAX_ACTIVE_PER_STAGE)
        .map(|n| fx.record(&format!("busy-{n}"), 10).1)
        .collect();
    let pred = fx.settled("pred", Outcome::Succeeded);
    let older = fx.queued("older", 5, std::slice::from_ref(&pred));
    let newer = fx.queued("newer", 1, &[pred]);
    assert!(advance_queues(&fx.work).is_empty(), "started past the cap");
    settle(&active[0], Outcome::Succeeded);
    let started = advance_queues(&fx.work);
    let dirs: Vec<_> = started.iter().map(|d| d.dir.clone()).collect();
    assert_eq!(dirs, vec![older]);
    assert_eq!(fx.state("newer").phase, Phase::Queued);
    assert_eq!(dequeued(&newer), 0);
}

#[test]
fn cancel_file_settles_a_queued_unit_without_a_boundary() {
    let fx = fx();
    let (pred, _) = fx.record("pred", 10);
    let dir = fx.queued("succ", 1, &[pred]);
    let request = CancelRequest {
        reason: "not needed".to_string(),
        requested_at: Utc::now(),
        by: "session-lead".to_string(),
    };
    write_cancel(&dir, &request).expect("cancel");
    assert!(advance_queues(&fx.work).is_empty());
    let state = fx.state("succ");
    assert_eq!(state.phase, Phase::Terminal);
    assert_eq!(state.outcome, Some(Outcome::Cancelled));
    assert_eq!(
        state.outcome_reason.as_deref(),
        Some("cancelled while queued: not needed")
    );
    assert_eq!(state.ownership, Ownership::Released);
    assert!(dir.join("supervisor.json").exists(), "no tombstone");
    assert!(!dir.join("boundary.pending").exists());
}

#[test]
fn dequeue_happens_once() {
    let fx = fx();
    let pred = fx.settled("pred", Outcome::Succeeded);
    let dir = fx.queued("succ", 1, &[pred]);
    assert_eq!(advance_queues(&fx.work).len(), 1);
    assert!(advance_queues(&fx.work).is_empty());
    assert_eq!(dequeued(&dir), 1);
    let state = fx.state("succ");
    assert_eq!(state.phase, Phase::Admitted);
    assert!(state.startable_since > state.manifest.created_at);
}

#[test]
fn a_ready_unit_with_a_leftover_tombstone_is_settled_not_started() {
    let fx = fx();
    let pred = fx.settled("pred", Outcome::Succeeded);
    let dir = fx.queued("succ", 1, std::slice::from_ref(&pred));
    // A daemon stop that died between the tombstone and the Terminal append.
    assert!(tombstone(&dir), "tombstone");
    assert!(advance_queues(&fx.work).is_empty(), "started a dead unit");
    assert_eq!(dequeued(&dir), 0);
    let state = fx.state("succ");
    assert_eq!(state.outcome, Some(Outcome::Cancelled));
    assert_eq!(
        state.outcome_reason.as_deref(),
        Some("daemon stopped while the unit was queued")
    );
    assert_eq!(state.ownership, Ownership::Released);
}

#[test]
fn cancel_queued_settles_every_queued_unit() {
    let fx = fx();
    let (pred, _) = fx.record("pred", 10);
    fx.queued("one", 2, std::slice::from_ref(&pred));
    fx.queued("two", 1, &[pred]);
    let reason = "daemon stopped while the unit was queued";
    assert_eq!(cancel_queued(&fx.work, reason).len(), 2);
    for unit in ["one", "two"] {
        let state = fx.state(unit);
        assert_eq!(state.outcome, Some(Outcome::Cancelled), "{unit}");
        assert_eq!(state.outcome_reason.as_deref(), Some(reason));
        assert_eq!(state.ownership, Ownership::Released);
    }
    assert_eq!(
        fx.state("pred").phase,
        Phase::Admitted,
        "a running unit was cancelled"
    );
}

#[test]
fn a_cascade_settles_one_hop_per_pass() {
    let fx = fx();
    let pred = fx.settled("pred", Outcome::Failed);
    let mid_dir = fx.queued("mid", 2, &[pred]);
    let mid = Predecessor {
        provider: Provider::Codex,
        unit_id: "mid".to_string(),
        invocation_id: mid_dir.file_name().expect("name").to_string_lossy().into(),
    };
    fx.queued("last", 1, &[mid]);
    advance_queues(&fx.work);
    assert_eq!(fx.state("mid").outcome, Some(Outcome::Cancelled));
    assert_eq!(fx.state("last").phase, Phase::Queued);
    advance_queues(&fx.work);
    let reason = fx.state("last").outcome_reason.expect("settled");
    assert!(reason.starts_with("predecessor codex:mid ("), "{reason}");
    assert!(
        reason.contains("ended cancelled: predecessor codex:pred"),
        "{reason}"
    );
}

#[test]
fn verdict_names_an_agy_predecessor_by_its_provider() {
    let mut a = done(Outcome::TimedOut, Ownership::Released);
    a.manifest.provider = Provider::Agy;
    let unit = queued_after(&[&a]);
    let expected = format!(
        "predecessor agy:pred ({}) ended timed_out: deadline expired",
        a.manifest.invocation_id
    );
    assert_eq!(verdict(&unit, &[a]), Verdict::Cancel(expected));
}
