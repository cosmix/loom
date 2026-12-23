use super::super::tests::write_pid_file;
use super::no_progress::failed_runs_reason;
use super::park_disposition_tests::corrupt_child_journal;
use super::park_tests::{block, fixture, Fixture};
use crate::fs::stage_store::{load_stage, update_stage};
use crate::models::review::Finding;
use crate::models::stage::{Stage, StageStatus};
use crate::orchestrator::monitor::events::CompletionEscalation;
use crate::orchestrator::monitor::MonitorEvent;
use crate::subagent_lifecycle::tests::append_idle_teammate;
use crate::verify::review::churn::load_review_churn;
use crate::verify::review::store::{
    finding_id, write_round, RecordedFinding, ReviewRound, RECORD_VERSION,
};
use chrono::Utc;
use std::path::Path;

#[test]
fn default_stage_has_no_failed_runs_reason() {
    assert_eq!(failed_runs_reason(&Stage::default(), Path::new(".")), None);
}

/// A parkable fixture whose writer is already gone, with `change` applied.
fn gone_writer(change: impl FnOnce(&mut Stage)) -> Fixture {
    let fixture = fixture(1);
    write_pid_file(&fixture.work, &fixture.session, Some(u64::MAX));
    update_stage("test-stage", &fixture.work, |stage| {
        change(stage);
        Ok(())
    })
    .unwrap();
    fixture
}

fn exhausted_runs(stage: &mut Stage) {
    stage.retry.failed_runs = 8;
}

fn deliver(fixture: &mut Fixture, session: &str, escalation: CompletionEscalation) {
    fixture
        .orchestrator
        .handle_one_event(MonitorEvent::CompletionBlocked {
            stage_id: "test-stage".into(),
            session_id: session.into(),
            fingerprint: "review-round-4".into(),
            repeat_count: 8,
            escalation,
        })
        .unwrap();
}

fn escalate(fixture: &mut Fixture, escalation: CompletionEscalation) {
    let session = fixture.session.id.clone();
    deliver(fixture, &session, escalation);
}

fn stage_of(fixture: &Fixture) -> Stage {
    load_stage("test-stage", &fixture.work).unwrap()
}

/// Four unscoped rounds, each leaving one finding open.
fn open_review_rounds(work: &Path) {
    for number in 1..=4 {
        let round = ReviewRound {
            version: RECORD_VERSION,
            round: number,
            agent_id: "reviewer".into(),
            harvested_at: Utc::now(),
            fingerprint: "sha256:0000".into(),
            base: String::new(),
            behaviour: Default::default(),
            files: Default::default(),
            malformed: None,
            scope: None,
            findings: vec![RecordedFinding {
                id: finding_id(number, 1),
                finding: Finding {
                    severity: "major".into(),
                    file: "src/a.rs".into(),
                    line: 1,
                    claim: "panics".into(),
                    scenario: Some("empty input".into()),
                    rule: None,
                },
            }],
            resolved: Vec::new(),
            unresolved: Vec::new(),
            suggestion_memory_ids: Vec::new(),
        };
        write_round(work, "test-stage", &round).unwrap();
    }
}

#[test]
fn an_exhausted_failed_run_counter_parks_with_the_run_limit_reason() {
    let mut fixture = gone_writer(exhausted_runs);
    let expected = failed_runs_reason(&stage_of(&fixture), &fixture.work).unwrap();

    escalate(&mut fixture, CompletionEscalation::NoProgress);

    let stage = stage_of(&fixture);
    assert_eq!(stage.status, StageStatus::NeedsHumanReview);
    assert_eq!(stage.review_reason.as_deref(), Some(expected.as_str()));
    assert!(expected.starts_with("run limit: 8 failed runs counted"));
}

#[test]
fn a_released_failed_run_counter_parks_nothing() {
    let mut fixture = gone_writer(exhausted_runs);
    update_stage("test-stage", &fixture.work, |stage| {
        stage.release_retry_bounds(Utc::now());
        Ok(())
    })
    .unwrap();

    escalate(&mut fixture, CompletionEscalation::NoProgress);

    assert_eq!(stage_of(&fixture).status, StageStatus::Executing);
}

#[test]
fn an_exhausted_review_cap_parks_with_the_cap_reason() {
    let mut fixture = gone_writer(|stage| stage.plan_version = 2);
    open_review_rounds(&fixture.work);
    let expected = load_review_churn(&fixture.work, "test-stage", None)
        .unwrap()
        .park_reason("test-stage");

    escalate(&mut fixture, CompletionEscalation::ReviewNoProgress);

    let stage = stage_of(&fixture);
    assert_eq!(stage.status, StageStatus::NeedsHumanReview);
    assert_eq!(stage.review_reason.as_deref(), Some(expected.as_str()));
}

#[test]
fn a_moved_review_release_parks_nothing() {
    let mut fixture = gone_writer(|stage| stage.plan_version = 2);
    open_review_rounds(&fixture.work);
    update_stage("test-stage", &fixture.work, |stage| {
        stage.release_retry_bounds(Utc::now());
        Ok(())
    })
    .unwrap();

    escalate(&mut fixture, CompletionEscalation::ReviewNoProgress);

    assert_eq!(stage_of(&fixture).status, StageStatus::Executing);
}

#[test]
fn a_stale_session_parks_nothing() {
    let mut fixture = gone_writer(exhausted_runs);

    deliver(
        &mut fixture,
        "stale-session",
        CompletionEscalation::NoProgress,
    );

    assert_eq!(stage_of(&fixture).status, StageStatus::Executing);
}

#[test]
fn an_active_child_defers_the_park() {
    let mut fixture = gone_writer(exhausted_runs);
    append_idle_teammate(&fixture.work, "test-stage", &fixture.session.id).unwrap();

    escalate(&mut fixture, CompletionEscalation::NoProgress);

    assert_eq!(stage_of(&fixture).status, StageStatus::Executing);
    assert!(fixture
        .orchestrator
        .active_sessions
        .contains_key("test-stage"));
}

/// The writer may still hold the stage, so the review names both what blocked
/// the completion and what is uncertain.
#[test]
fn an_uncertain_child_parks_with_the_cap_reason_and_the_doubt() {
    let mut fixture = gone_writer(|stage| stage.plan_version = 2);
    open_review_rounds(&fixture.work);
    let cap = load_review_churn(&fixture.work, "test-stage", None)
        .unwrap()
        .park_reason("test-stage");
    corrupt_child_journal(&fixture.work);

    escalate(&mut fixture, CompletionEscalation::ReviewNoProgress);

    let reason = stage_of(&fixture).review_reason.unwrap();
    assert!(reason.contains(&cap), "{reason}");
    assert!(
        reason.contains("writer ownership unknown (subagents: "),
        "{reason}"
    );
    assert!(reason.contains(&fixture.session.id), "{reason}");
}

#[test]
fn a_blocker_escalation_keeps_its_text() {
    let mut fixture = fixture(2);
    write_pid_file(&fixture.work, &fixture.session, Some(u64::MAX));

    block(&mut fixture);

    let expected = format!(
        "completion blocked {} after 2 verified attempts: daemon_offline; fix it, then approve, \
         force-complete or reject the review",
        crate::handoff::short_fingerprint(&fixture.fingerprint)
    );
    assert_eq!(
        stage_of(&fixture).review_reason.as_deref(),
        Some(expected.as_str())
    );
}
