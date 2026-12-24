//! Which session speaks for a stage in a merge state or awaiting adjudication,
//! and what the resolver's or judge's activity reads as. `stage.session` keeps
//! naming the worker that finished.

use super::tests::{make_test_stage, temp_work_dir};
use super::*;
use crate::fs::session_files::save_session;
use crate::models::constants::STALENESS_THRESHOLD_SECS;
use crate::models::session::SessionStatus;
use crate::orchestrator::monitor::heartbeat::{merge_heartbeat_path, write_heartbeat, Heartbeat};
use crate::orchestrator::terminal::launch::write_test_pid_identity;
use crate::status::attention_model::attention_entries;
use crate::status::data::ActivityStatus;

/// A merge stage whose worker `worker-1` finished (`Completed`, pid gone) and
/// is still the one `stage.session` names.
fn merging_stage_with_ended_worker(status: StageStatus) -> (Stage, Session) {
    let mut stage = make_test_stage("stage-1", status);
    stage.session = Some("worker-1".to_string());
    let mut worker = Session::new();
    worker.id = "worker-1".to_string();
    worker.stage_id = Some("stage-1".to_string());
    worker.status = SessionStatus::Completed;
    worker.pid = Some(999_999_999);
    (stage, worker)
}

/// A running tmux resolver for `stage-1` whose process is this test's own.
fn live_resolver() -> Session {
    let mut resolver = Session::new();
    resolver.id = "resolver-1".to_string();
    resolver.session_type = SessionType::Merge;
    resolver.stage_id = Some("stage-1".to_string());
    resolver.status = SessionStatus::Running;
    resolver.pid = Some(std::process::id());
    resolver
}

/// A running tmux judge for `stage-1` whose process is this test's own.
fn live_judge() -> Session {
    let mut judge = live_resolver();
    judge.id = "judge-1".to_string();
    judge.session_type = SessionType::Adjudication;
    judge
}

#[test]
fn a_live_resolver_speaks_for_a_merge_stage_whose_named_worker_ended() {
    let (_tmp, work_dir) = temp_work_dir();
    for status in [StageStatus::MergeConflict, StageStatus::MergeBlocked] {
        let (stage, worker) = merging_stage_with_ended_worker(status);

        let summary = build_stage_summary(&stage, &[worker, live_resolver()], &work_dir);

        assert_eq!(summary.pid, Some(std::process::id()));
        assert!(summary.session_alive);
        assert_eq!(summary.session_type, Some(SessionType::Merge));
        assert_eq!(
            summary.merge_resolver_session.as_deref(),
            Some("resolver-1")
        );
    }
}

#[test]
fn the_newest_live_resolver_speaks_whatever_the_record_order() {
    let (_tmp, work_dir) = temp_work_dir();
    let (stage, worker) = merging_stage_with_ended_worker(StageStatus::MergeConflict);
    let mut older = live_resolver();
    older.id = "resolver-old".to_string();
    older.created_at -= chrono::Duration::minutes(10);
    let newer = live_resolver();

    for sessions in [
        vec![worker.clone(), older.clone(), newer.clone()],
        vec![worker, newer, older],
    ] {
        let summary = build_stage_summary(&stage, &sessions, &work_dir);

        assert_eq!(
            summary.merge_resolver_session.as_deref(),
            Some("resolver-1")
        );
    }
}

#[test]
fn the_ended_worker_still_speaks_when_no_resolver_is_live() {
    let (_tmp, work_dir) = temp_work_dir();
    let (stage, worker) = merging_stage_with_ended_worker(StageStatus::MergeConflict);
    let mut gone = live_resolver();
    gone.pid = Some(999_999_999);

    let summary = build_stage_summary(&stage, &[worker, gone], &work_dir);

    assert!(!summary.session_alive);
    assert_eq!(summary.session_type, Some(SessionType::Stage));
    assert_eq!(summary.merge_resolver_session, None);
}

#[test]
fn a_live_resolver_does_not_replace_the_worker_outside_a_merge_state() {
    let (_tmp, work_dir) = temp_work_dir();
    let (stage, worker) = merging_stage_with_ended_worker(StageStatus::Completed);

    let summary = build_stage_summary(&stage, &[worker, live_resolver()], &work_dir);

    assert!(!summary.session_alive);
    assert_eq!(summary.session_type, Some(SessionType::Stage));
    assert_eq!(summary.merge_resolver_session, None);
}

#[test]
fn a_live_judge_speaks_for_an_adjudicating_stage_whose_named_worker_ended() {
    let (_tmp, work_dir) = temp_work_dir();
    let (stage, worker) = merging_stage_with_ended_worker(StageStatus::NeedsAdjudication);

    let summary = build_stage_summary(&stage, &[worker, live_judge()], &work_dir);

    assert_eq!(summary.pid, Some(std::process::id()));
    assert!(summary.session_alive);
    assert_eq!(summary.session_type, Some(SessionType::Adjudication));
    assert_eq!(summary.merge_resolver_session, None);
}

#[test]
fn the_ended_worker_still_speaks_when_no_judge_is_live() {
    let (_tmp, work_dir) = temp_work_dir();
    let (stage, worker) = merging_stage_with_ended_worker(StageStatus::NeedsAdjudication);
    let mut gone = live_judge();
    gone.status = SessionStatus::Completed;
    gone.pid = Some(999_999_999);

    let summary = build_stage_summary(&stage, &[worker, gone], &work_dir);

    assert_eq!(summary.pid, Some(999_999_999));
    assert!(!summary.session_alive);
}

#[test]
fn a_live_judge_does_not_replace_the_worker_outside_adjudication() {
    let (_tmp, work_dir) = temp_work_dir();
    let (stage, worker) = merging_stage_with_ended_worker(StageStatus::Executing);

    let summary = build_stage_summary(&stage, &[worker, live_judge()], &work_dir);

    assert_eq!(summary.pid, Some(999_999_999));
    assert!(!summary.session_alive);
}

#[test]
fn a_resolver_is_measured_from_its_spawn_until_it_makes_a_tool_call() {
    let (_tmp, work_dir) = temp_work_dir();
    let (stage, worker) = merging_stage_with_ended_worker(StageStatus::MergeConflict);
    let silence = STALENESS_THRESHOLD_SECS + 60;
    let mut resolver = live_resolver();
    resolver.created_at = Utc::now() - chrono::Duration::seconds(i64::try_from(silence).unwrap());
    // The worker's heartbeat is fresh, and says nothing of the resolver.
    let mut worker_beat = Heartbeat::new(stage.id.clone(), worker.id.clone());
    worker_beat.last_tool = Some("Bash".to_string());
    write_heartbeat(work_dir.root(), &worker_beat).unwrap();
    let sessions = [worker, resolver.clone()];

    let idle = build_stage_summary(&stage, &sessions, &work_dir);

    assert_eq!(idle.activity_status, ActivityStatus::Stale);
    assert!(idle.staleness_secs.is_some_and(|secs| secs >= silence));
    assert_eq!(idle.last_tool, None);

    std::fs::write(
        merge_heartbeat_path(work_dir.root(), &stage.id),
        serde_json::to_string(&Heartbeat::new(stage.id.clone(), resolver.id.clone())).unwrap(),
    )
    .unwrap();

    let working = build_stage_summary(&stage, &sessions, &work_dir);

    assert_eq!(working.activity_status, ActivityStatus::Working);
    assert!(working.staleness_secs.is_some_and(|secs| secs < 60));
}

/// Whether the attention entry of `stage`, whose only session record is
/// `session`, offers approve as something to run now.
fn offers_approve(stage: &Stage, session: &Session, work_dir: &WorkDir) -> bool {
    save_session(session, work_dir.root()).unwrap();
    let summary = build_stage_summary(stage, std::slice::from_ref(session), work_dir);
    assert!(summary.session_alive, "the pid is this test's own");
    attention_entries(&[summary])[0].has_human_review_choices
}

/// A record of `kind` for `stage-1` that names this test's own process, which
/// also stands for an unrelated process that took a dead agent's pid.
fn session_with_a_live_pid(kind: SessionType, work_dir: &WorkDir) -> Session {
    let mut session = Session::new();
    session.session_type = kind;
    session.assign_to_stage("stage-1".to_string());
    session.status = SessionStatus::Running;
    session.pid = Some(std::process::id());
    write_test_pid_identity(work_dir.root(), &session, std::process::id()).unwrap();
    session
}

#[test]
fn a_parked_stage_offers_approve_when_its_newest_session_ended_whatever_its_pid_names() {
    let (_tmp, work_dir) = temp_work_dir();
    let stage = make_test_stage("stage-1", StageStatus::NeedsHumanReview);
    let mut worker = session_with_a_live_pid(SessionType::Stage, &work_dir);
    assert!(!offers_approve(&stage, &worker, &work_dir), "running");

    for ended in [
        SessionStatus::Completed,
        SessionStatus::Crashed,
        SessionStatus::ContextExhausted,
    ] {
        worker.status = ended.clone();
        assert!(offers_approve(&stage, &worker, &work_dir), "{ended:?}");
    }
}

#[test]
fn only_an_agent_that_writes_a_parked_stages_tree_counts_as_its_running_agent() {
    let running = |stage: &Stage, kind: SessionType| {
        let (_tmp, work_dir) = temp_work_dir();
        let session = session_with_a_live_pid(kind, &work_dir);
        save_session(&session, work_dir.root()).unwrap();
        build_stage_summary(stage, &[session], &work_dir).review_agent_running
    };
    let mut parked = make_test_stage("stage-1", StageStatus::NeedsHumanReview);
    parked.plan_version = 2;
    assert!(running(&parked, SessionType::Stage));
    assert!(running(&parked, SessionType::Contract));
    assert!(!running(&parked, SessionType::Adjudication));
    assert!(!running(&parked, SessionType::Merge));

    let executing = make_test_stage("stage-1", StageStatus::Executing);
    assert!(!running(&executing, SessionType::Stage));
}

/// A running record is believed only with the process identity loom recorded for
/// it, which approve asks for too: the pid in the record proves nothing.
#[test]
fn a_running_record_without_a_process_identity_leaves_approve_offered() {
    let (_tmp, work_dir) = temp_work_dir();
    let stage = make_test_stage("stage-1", StageStatus::NeedsHumanReview);
    let mut worker = session_with_a_live_pid(SessionType::Stage, &work_dir);
    worker.created_at -= chrono::Duration::hours(1);
    let pids = work_dir.root().join("pids");
    std::fs::remove_dir_all(&pids).unwrap();

    assert!(offers_approve(&stage, &worker, &work_dir));
}
