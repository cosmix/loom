//! The tree-writer evidence, the autorun decision, the quiet period, the
//! marker and the submit/cancel steps of the daemon's own check.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Duration, Utc};
use serde_json::json;
use tempfile::TempDir;

use super::AutorunAction::{CancelOwn, Evaluate, Wait};
use super::*;
use crate::fs::session_files::save_session;
use crate::fs::stage_store::{create_stage, update_stage};
use crate::host_verify::store::{load_current, save_current};
use crate::host_verify::tests_submit::{
    request, state_root, subset, HEAD_A, STAGE as SUBMIT_STAGE,
};
use crate::host_verify::{new_job_id, JobKind, JobRecord, JobState};
use crate::models::session::{Session, SessionStatus};
use crate::models::stage::{
    units::{Lane, UnitSpec},
    Stage,
};
use crate::native_worker::gate::tests::seed_active_worker;
use crate::subagent_lifecycle::{
    LifecycleProducer, LifecycleRecord, LifecycleState, WorkerIdentity, LIFECYCLE_VERSION,
};
use crate::units::decide::fill::entry_for;
use crate::units::queue::{self, QueueEntry, UnitState, Verdict};
use crate::verify::criteria::CachePolicy;

const STAGE: &str = "s1";
const SESSION: &str = "session-1";
const ENGINEER: &str = "loom-software-engineer";
const EARLY: &str = "2026-09-14T09:59:00Z";
const LATE: &str = "2026-09-14T10:30:00Z";

fn at(text: &str) -> DateTime<Utc> {
    text.parse().unwrap()
}

fn append(path: &Path, row: &serde_json::Value) {
    let mut text = fs::read_to_string(path).unwrap_or_default();
    text.push_str(&format!("{row}\n"));
    fs::write(path, text).unwrap();
}

fn ledger_dir(work: &Path) -> PathBuf {
    let dir = work.join("subagents").join(STAGE);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn start_at(work: &Path, (agent_type, agent_id): (&str, &str), ts: &str) {
    let row = json!({
        "stage_id": STAGE,
        "loom_session_id": SESSION,
        "parent_session_id": "parent",
        "agent_id": agent_id,
        "agent_type": agent_type,
        "ts": ts,
    });
    append(&ledger_dir(work).join("starts.jsonl"), &row);
}

/// A stop record of `agent_id` under the parent session `parent`.
fn stop_row(agent_id: &str, parent: &str, observed_at: DateTime<Utc>) -> serde_json::Value {
    let record = LifecycleRecord {
        version: LIFECYCLE_VERSION,
        event_id: format!("sha256:{agent_id}:{parent}:{}", observed_at.timestamp()),
        producer: LifecycleProducer::ClaudeSubagentStop,
        identity: WorkerIdentity::ClaudeSubagent {
            stage_id: STAGE.to_string(),
            loom_session_id: SESSION.to_string(),
            parent_session_id: parent.to_string(),
            agent_id: agent_id.to_string(),
            agent_type: ENGINEER.to_string(),
            transcript_path: PathBuf::from("transcript.jsonl"),
        },
        observed_at,
        state: LifecycleState::Completed,
        evidence: json!({}),
    };
    serde_json::to_value(record).unwrap()
}

fn stop_at(work: &Path, agent_id: &str, observed_at: DateTime<Utc>) {
    let row = stop_row(agent_id, "parent", observed_at);
    append(&ledger_dir(work).join("lifecycle.jsonl"), &row);
}

fn writers(work: &Path) -> TreeWriters {
    tree_writers(work, STAGE, SESSION)
}

fn queued_writer(id: &str) -> QueueEntry {
    entry_for(
        &UnitSpec {
            id: id.into(),
            owns: Vec::new(),
            creates: Vec::new(),
            changes: Vec::new(),
            brief: "brief.md".into(),
            after: Vec::new(),
            lane: Lane::Haiku,
            effort: None,
            facts: Default::default(),
            check: Vec::new(),
            why: String::new(),
        },
        &Default::default(),
    )
}

fn write_queue(work: &Path, units: Vec<QueueEntry>, drained: bool) {
    queue::update(work, STAGE, |queue| {
        queue.units = units;
        queue.unscoped_review_queued = drained;
        queue.drained_at = drained.then(Utc::now);
        Ok(())
    })
    .unwrap();
}

#[test]
fn a_unit_queued_and_not_spawned_keeps_the_gate_from_starting() {
    let work = TempDir::new().unwrap();
    write_queue(work.path(), vec![queued_writer("parser")], false);

    let found = writers(work.path());
    assert!(found.writing());
    assert!(found.out.is_empty());
    assert!(!found.started);
    assert_eq!(found.queued, ["parser"]);
}

#[test]
fn an_unconfirmed_check_and_a_requeued_unit_keep_writing_true() {
    let work = TempDir::new().unwrap();
    let mut unconfirmed = queued_writer("parser");
    unconfirmed.state = UnitState::Ended;
    unconfirmed.verdict = Some(Verdict::Unconfirmed);
    let mut retry = queued_writer("lexer");
    retry.attempt = 2;
    retry.lane = Lane::Sonnet;

    for (entry, id) in [(unconfirmed, "parser"), (retry, "lexer")] {
        write_queue(work.path(), vec![entry], false);
        let found = writers(work.path());
        assert!(found.writing());
        assert_eq!(found.queued, [id]);
    }
}

#[test]
fn a_drained_queue_does_not() {
    let work = TempDir::new().unwrap();
    let mut passed = queued_writer("parser");
    passed.state = UnitState::Ended;
    passed.verdict = Some(Verdict::Passed);
    write_queue(work.path(), vec![passed], true);

    let found = writers(work.path());
    assert!(!found.writing());
    assert!(found.queued.is_empty());
}

#[test]
fn an_unreadable_queue_keeps_the_gate_from_starting() {
    let work = TempDir::new().unwrap();
    write_queue(work.path(), vec![queued_writer("parser")], false);
    let path = queue::stage_dir(work.path(), STAGE)
        .unwrap()
        .join("queue.json");
    fs::write(path, "invalid queue").unwrap();

    let found = writers(work.path());
    assert!(found.writing());
    assert_eq!(found.queued, ["<unreadable queue>"]);
    assert!(found.out.is_empty());
}

fn write_stage(work: &Path) {
    let stage = Stage {
        id: STAGE.to_owned(),
        session: Some(SESSION.to_owned()),
        ..Stage::new(STAGE.to_owned(), None)
    };
    create_stage(&stage, work).unwrap();
}

fn live_contract_session(work: &Path) -> Session {
    let mut writer = Session::new_contract(STAGE);
    writer.status = SessionStatus::Running;
    writer.pid = Some(std::process::id());
    save_session(&writer, work).unwrap();
    update_stage(STAGE, work, |stage| {
        stage.unit_record.contract_session = Some(writer.id.clone());
        Ok(())
    })
    .unwrap();
    writer
}

#[test]
fn a_live_contract_writer_is_writing() {
    let work = TempDir::new().unwrap();
    write_stage(work.path());
    let writer = live_contract_session(work.path());
    let found = writers(work.path());
    assert_eq!(found.contract_writer.as_deref(), Some(writer.id.as_str()));
    assert!(found.writing());
}

#[test]
fn a_retired_or_dead_contract_writer_is_not_writing() {
    let work = TempDir::new().unwrap();
    let work = work.path();
    write_stage(work);
    assert!(!writers(work).writing());

    let mut writer = live_contract_session(work);
    writer.status = SessionStatus::Completed;
    save_session(&writer, work).unwrap();
    assert!(!writers(work).writing());

    writer.status = SessionStatus::Running;
    writer.pid = Some(u32::MAX);
    save_session(&writer, work).unwrap();
    assert!(!writers(work).writing());
}

#[test]
fn read_only_agents_out_are_not_writing() {
    let work = TempDir::new().unwrap();
    for (index, agent_type) in READ_ONLY_AGENT_TYPES.iter().enumerate() {
        start_at(work.path(), (agent_type, &format!("ro-{index}")), EARLY);
    }
    let found = writers(work.path());
    assert!(!found.writing(), "{found:?}");
    assert!(!found.started);
}

#[test]
fn an_engineer_out_is_writing_and_named() {
    let work = TempDir::new().unwrap();
    start_at(work.path(), (ENGINEER, "agent-7"), EARLY);
    start_at(work.path(), (REVIEWER_AGENT_TYPE, "rev-1"), EARLY);
    let found = writers(work.path());
    assert!(found.writing());
    assert!(found.started);
    assert_eq!(found.out, [(ENGINEER.to_string(), "agent-7".to_string())]);
}

#[test]
fn a_stop_after_the_latest_start_returns_the_writer() {
    let work = TempDir::new().unwrap();
    start_at(work.path(), (ENGINEER, "agent-1"), EARLY);
    stop_at(work.path(), "agent-1", Utc::now());
    let found = writers(work.path());
    assert!(!found.writing(), "{found:?}");
    assert!(found.started);
}

#[test]
fn the_quiet_key_changes_when_a_writer_starts_again() {
    let work = TempDir::new().unwrap();
    start_at(work.path(), (ENGINEER, "agent-1"), EARLY);
    stop_at(work.path(), "agent-1", at("2026-09-14T10:00:00Z"));
    let first = writers(work.path()).quiet_key;
    start_at(work.path(), (REVIEWER_AGENT_TYPE, "rev-1"), LATE);
    assert_eq!(writers(work.path()).quiet_key, first);
    start_at(work.path(), (ENGINEER, "agent-1"), LATE);
    assert_ne!(writers(work.path()).quiet_key, first);
}

#[test]
fn an_active_native_unit_is_writing() {
    let work = TempDir::new().unwrap();
    seed_active_worker(work.path(), STAGE, "unit-a");
    let found = writers(work.path());
    assert!(found.writing(), "{found:?}");
    assert!(found.started);
    assert!(found.out.is_empty());
    assert!(found.native.is_some());
}

fn view(kind: AutorunKind) -> AutorunView<'static> {
    AutorunView {
        kind,
        session_id: "s1",
        writing: false,
        started: true,
        settled: true,
        quiet_key: "k1",
        marker: None,
        live: None,
    }
}

fn job(kind: JobKind, state: JobState, requests: &[&str]) -> JobRecord {
    JobRecord {
        id: new_job_id(),
        submission_order: 1,
        stage_id: STAGE.to_string(),
        session_id: SESSION.to_string(),
        kind,
        head: HEAD_A.to_string(),
        tree_digest: "b".repeat(64),
        cache: CachePolicy::Use,
        criteria: None,
        contracts: false,
        at_base: false,
        state,
        requests: requests.iter().map(|id| id.to_string()).collect(),
        queued_at: Utc::now(),
        started_at: None,
        finished_at: None,
        pid: None,
        detail: None,
    }
}

fn marker(session: &str, key: &str, job_id: Option<String>) -> AutorunMarker {
    AutorunMarker {
        session_id: session.to_string(),
        quiet_key: key.to_string(),
        job_id,
    }
}

fn check_cases(cases: &[(AutorunView<'_>, AutorunAction)]) {
    for (index, (case, want)) in cases.iter().enumerate() {
        assert_eq!(decide_autorun(case), *want, "case {index}: {case:?}");
    }
}

fn unsettled(view: AutorunView<'_>) -> AutorunView<'_> {
    AutorunView {
        settled: false,
        ..view
    }
}

fn with_live<'a>(base: AutorunView<'a>, live: &'a JobRecord) -> AutorunView<'a> {
    AutorunView {
        live: Some(live),
        ..base
    }
}

fn with_marker<'a>(base: AutorunView<'a>, marker: &'a AutorunMarker) -> AutorunView<'a> {
    AutorunView {
        marker: Some(marker),
        ..base
    }
}

#[test]
fn decide_autorun_follows_its_rules() {
    writers_out_cases();
    marker_cases();
    integration_verify_cases();
}

/// A writer is out: the daemon's own live check is cancelled, anything else waits.
fn writers_out_cases() {
    let standard = view(AutorunKind::Standard);
    let own = job(JobKind::Check, JobState::Running, &["autorun-1"]);
    let mixed = job(JobKind::Check, JobState::Running, &["autorun-1", "r1"]);
    let ended_own = job(JobKind::Check, JobState::Passed, &["autorun-1"]);
    let writing = AutorunView {
        writing: true,
        ..standard
    };
    check_cases(&[
        (writing, Wait),
        (with_live(writing, &own), CancelOwn),
        (with_live(writing, &mixed), Wait),
        (with_live(writing, &ended_own), Wait),
        (with_live(standard, &mixed), Wait),
    ]);
}

/// A standard stage evaluates once per quiet point: the marker's key and session decide.
fn marker_cases() {
    let standard = view(AutorunKind::Standard);
    let same = marker("s1", "k1", None);
    let other_key = marker("s1", "k0", None);
    let other_session = marker("s0", "k1", None);
    let never_started = AutorunView {
        started: false,
        ..standard
    };
    check_cases(&[
        (standard, Evaluate),
        (unsettled(standard), Wait),
        (never_started, Wait),
        (with_marker(standard, &same), Wait),
        (with_marker(standard, &other_key), Evaluate),
        (with_marker(standard, &other_session), Evaluate),
    ]);
}

/// An integration-verify stage is ready once settled, whether or not a worker ever started.
fn integration_verify_cases() {
    let iv = AutorunView {
        started: false,
        ..view(AutorunKind::IntegrationVerify)
    };
    let mixed = job(JobKind::Check, JobState::Running, &["autorun-1", "r1"]);
    let same = marker("s1", "k1", None);
    check_cases(&[
        (iv, Evaluate),
        (unsettled(iv), Wait),
        (with_marker(iv, &same), Wait),
        (with_live(iv, &mixed), Wait),
    ]);
}

fn quiet_since(work: &Path) -> DateTime<Utc> {
    let seen: QuietSeen = load_stage_json(work, (STAGE, QUIET_FILE), MARKER_MAX_BYTES)
        .unwrap()
        .expect("the quiet record");
    seen.since
}

fn settled(work: &Path, now: DateTime<Utc>) -> bool {
    settled_quiet(work, STAGE, SESSION, &writers(work), now).unwrap()
}

#[test]
fn a_writer_out_blocks_settling() {
    let work = TempDir::new().unwrap();
    let work = work.path();
    write_stage(work);
    let t0 = at("2026-12-01T12:00:00Z");
    let period = Duration::seconds(QUIET_PERIOD_SECS);
    let writer_seen = t0 + period;
    assert!(!settled(work, t0));
    assert!(settled(work, writer_seen));

    live_contract_session(work);
    assert!(!settled(work, writer_seen));
    let still_live = writer_seen + period;
    assert!(!settled(work, still_live));
    assert_eq!(quiet_since(work), writer_seen);

    update_stage(STAGE, work, |stage| {
        stage.unit_record.contract_session = None;
        Ok(())
    })
    .unwrap();
    let retired = still_live + Duration::seconds(1);
    assert!(!settled(work, retired));
    assert!(!settled(work, retired + period - Duration::seconds(1)));
    assert!(settled(work, retired + period));
}

#[test]
fn the_quiet_period_starts_at_the_first_quiet_observation() {
    let work = TempDir::new().unwrap();
    let work = work.path();
    start_at(work, (ENGINEER, "agent-1"), EARLY);
    stop_at(work, "agent-1", Utc::now());
    let t0 = at("2026-12-01T12:00:00Z");

    assert!(!settled(work, t0));
    assert_eq!(quiet_since(work), t0);
    assert!(!settled(work, t0 + Duration::seconds(89)));
    assert_eq!(quiet_since(work), t0);
    assert!(settled(work, t0 + Duration::seconds(QUIET_PERIOD_SECS)));

    start_at(work, (ENGINEER, "agent-2"), LATE);
    assert!(!settled(work, t0 + Duration::seconds(500)));
    assert_eq!(quiet_since(work), t0);
}

#[test]
fn a_new_writer_start_restarts_the_quiet_period() {
    let work = TempDir::new().unwrap();
    let work = work.path();
    start_at(work, (ENGINEER, "agent-1"), EARLY);
    stop_at(work, "agent-1", Utc::now());
    let t0 = at("2026-12-01T12:00:00Z");
    assert!(!settled(work, t0));

    start_at(work, (ENGINEER, "agent-2"), LATE);
    stop_at(work, "agent-2", at("2026-09-14T10:31:00Z"));
    let seen = t0 + Duration::seconds(100);
    assert!(!settled(work, seen));
    assert_eq!(quiet_since(work), seen);
    assert!(!settled(work, seen + Duration::seconds(50)));
    assert!(settled(work, seen + Duration::seconds(90)));
}

#[test]
fn a_marker_of_an_interrupted_or_unjoined_cancelled_job_no_longer_holds() {
    let (_dir, work) = state_root();
    let holds = |record: Option<JobRecord>, id: Option<String>| {
        if let Some(record) = &record {
            save_current(&work, record).unwrap();
        }
        marker_holds(&work, STAGE, &marker("s1", "k1", id)).unwrap()
    };
    let saved = |state, requests: &[&str]| {
        let record = job(JobKind::Check, state, requests);
        let id = Some(record.id.clone());
        (Some(record), id)
    };
    let (record, id) = saved(JobState::Interrupted, &["autorun-1"]);
    assert!(!holds(record, id));
    let (record, id) = saved(JobState::Cancelled, &["autorun-1"]);
    assert!(!holds(record, id));
    let (record, id) = saved(JobState::Cancelled, &["autorun-1", "r1"]);
    assert!(holds(record, id));
    let (record, id) = saved(JobState::Passed, &["autorun-1"]);
    assert!(holds(record, id));
    assert!(holds(None, None));
    assert!(!holds(None, Some(new_job_id())));
}

#[test]
fn a_cancelled_unjoined_job_pruned_from_disk_does_not_hold() {
    let (_dir, work) = state_root();
    let cancelled = job(JobKind::Check, JobState::Cancelled, &["autorun-1"]);
    let held = marker("s1", "k1", Some(cancelled.id.clone()));
    let newer = (0..3).map(|_| job(JobKind::Check, JobState::Passed, &["r1"]));
    let mut newest = String::new();
    for (index, record) in std::iter::once(cancelled.clone()).chain(newer).enumerate() {
        save_current(&work, &record).unwrap();
        store::save_job_file(&work, STAGE, &record.id, "applied", b"done").unwrap();
        let dir = fs::File::open(store::job_dir(&work, STAGE, &record.id).unwrap()).unwrap();
        let aged = std::time::SystemTime::UNIX_EPOCH
            + std::time::Duration::from_secs(1_000 + index as u64);
        dir.set_modified(aged).unwrap();
        newest = record.id;
    }
    assert!(!marker_holds(&work, STAGE, &held).unwrap());

    store::prune_jobs(&work, STAGE, &newest).unwrap();

    assert!(!store::job_dir(&work, STAGE, &cancelled.id)
        .unwrap()
        .exists());
    assert!(!marker_holds(&work, STAGE, &held).unwrap());
}

#[test]
fn cancel_own_autorun_cancels_only_a_daemon_check() {
    let (_dir, work) = state_root();
    let own = job(JobKind::Check, JobState::Queued, &["autorun-1"]);
    save_current(&work, &own).unwrap();
    let cancelled = cancel_own_autorun(&work, STAGE, "tree changing").unwrap();
    let cancelled = cancelled.expect("the daemon's own check is cancelled");
    assert_eq!(cancelled.state, JobState::Cancelled);
    assert_eq!(
        load_current(&work, STAGE).unwrap().unwrap().state,
        JobState::Cancelled
    );

    let shared = job(JobKind::Check, JobState::Running, &["autorun-1", "r1"]);
    save_current(&work, &shared).unwrap();
    assert!(cancel_own_autorun(&work, STAGE, "x").unwrap().is_none());
    assert_eq!(
        load_current(&work, STAGE).unwrap().unwrap().state,
        JobState::Running
    );

    let complete = job(JobKind::Complete, JobState::Queued, &["autorun-2"]);
    save_current(&work, &complete).unwrap();
    assert!(cancel_own_autorun(&work, STAGE, "x").unwrap().is_none());
    assert_eq!(
        load_current(&work, STAGE).unwrap().unwrap().state,
        JobState::Queued
    );
}

#[test]
fn submit_if_idle_queues_only_on_an_idle_stage() {
    let (_dir, work) = state_root();
    let now = Utc::now();
    let auto = request("autorun-1", HEAD_A, false);
    let queued = submit_if_idle(&work, &auto, now)
        .unwrap()
        .expect("idle stage queues");
    assert_eq!(queued.state, JobState::Queued);
    assert_eq!(queued.requests, ["autorun-1"]);

    let again = request("autorun-2", HEAD_A, false);
    assert!(submit_if_idle(&work, &again, now).unwrap().is_none());
    assert!(submit_if_idle(&work, &subset("autorun-3", &[0]), now)
        .unwrap()
        .is_none());
    assert_eq!(
        load_current(&work, SUBMIT_STAGE).unwrap().unwrap().id,
        queued.id
    );

    let mut ended = queued;
    ended.state = JobState::Passed;
    save_current(&work, &ended).unwrap();
    let refused = request("autorun-4", "not-a-head", false);
    assert!(submit_if_idle(&work, &refused, now).unwrap().is_none());
    assert_eq!(
        load_current(&work, SUBMIT_STAGE).unwrap().unwrap().id,
        ended.id
    );
}

#[test]
fn the_marker_round_trips_and_is_none_when_absent() {
    let (_dir, work) = state_root();
    assert_eq!(load_autorun_marker(&work, STAGE).unwrap(), None);
    let saved = marker("s1", "k1", Some(new_job_id()));
    save_autorun_marker(&work, STAGE, &saved).unwrap();
    assert_eq!(load_autorun_marker(&work, STAGE).unwrap(), Some(saved));
    let replaced = marker("s2", "k2", None);
    save_autorun_marker(&work, STAGE, &replaced).unwrap();
    assert_eq!(load_autorun_marker(&work, STAGE).unwrap(), Some(replaced));
}

#[test]
fn a_marker_seen_decided_stays_decided_after_its_job_is_pruned() {
    let (_dir, work) = state_root();
    let done = job(JobKind::Check, JobState::Passed, &["autorun-1"]);
    save_current(&work, &done).unwrap();
    save_autorun_marker(&work, STAGE, &marker("s1", "k1", Some(done.id.clone()))).unwrap();
    let load = || load_autorun_marker(&work, STAGE).unwrap().unwrap();
    assert!(marker_holds(&work, STAGE, &load()).unwrap());

    save_current(&work, &job(JobKind::Check, JobState::Passed, &["r1"])).unwrap();
    fs::remove_dir_all(store::job_dir(&work, STAGE, &done.id).unwrap()).unwrap();

    assert!(marker_holds(&work, STAGE, &load()).unwrap());
}

#[test]
fn a_writer_that_came_and_went_between_ticks_cancels_the_own_check() {
    let own = job(JobKind::Check, JobState::Running, &["autorun-1"]);
    let standard = view(AutorunKind::Standard);
    let same = marker("s1", "k1", Some(own.id.clone()));
    let other_key = marker("s1", "k0", Some(own.id.clone()));
    let other_session = marker("s0", "k0", Some(own.id.clone()));
    let live = with_live(standard, &own);
    check_cases(&[
        (with_marker(live, &other_key), CancelOwn),
        (with_marker(live, &same), Wait),
        (with_marker(live, &other_session), Wait),
        (live, Wait),
    ]);
}
