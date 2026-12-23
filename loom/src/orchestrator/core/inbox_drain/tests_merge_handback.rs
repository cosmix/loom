//! `merge-resolved` when the resolved content fails completion verification:
//! the stage goes back to a stage session once a merge commit is proved, and is
//! refused otherwise.

use crate::fs::inbox::LedgerOutcome;
use crate::fs::stage_store::{load_stage, update_stage};
use crate::models::session::SessionStatus;
use crate::models::stage::StageStatus;

use super::test_support::{fixture, Fixture, STAGE};
use super::tests_merge::{
    assert_refused, conflict_stage, git, orchestrator, repository, resolve, resolved_stage,
    worktree_of,
};

#[test]
fn merge_resolved_hands_failing_completion_back_without_replacing_original_proof() {
    let fx = fixture();
    let mut orchestrator = resolved_stage(&fx);
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.acceptance = vec![crate::models::stage::AcceptanceCriterion::Simple(
            "false".into(),
        )];
        Ok(())
    })
    .unwrap();
    let original = load_stage(STAGE, &fx.work_dir).unwrap().completed_commit;
    let main = git(&fx.repo_root, &["rev-parse", "main"]);
    assert_eq!(
        resolve(&fx, &mut orchestrator),
        Some(LedgerOutcome::Applied)
    );
    let stage = load_stage(STAGE, &fx.work_dir).unwrap();
    assert_eq!(stage.status, StageStatus::Queued);
    assert!(!stage.merged);
    assert_eq!(stage.completed_commit, original);
    assert_eq!(git(&fx.repo_root, &["rev-parse", "main"]), main);
}

/// Make the acceptance criteria of the fixture stage fail.
fn fail_acceptance(fx: &Fixture) {
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.acceptance = vec![crate::models::stage::AcceptanceCriterion::Simple(
            "false".into(),
        )];
        Ok(())
    })
    .unwrap();
}

#[test]
fn merge_resolved_with_failing_verification_and_no_merge_commit_is_refused() {
    let fx = fixture();
    repository(&fx);
    let own_commit = git(&worktree_of(&fx), &["rev-parse", "HEAD"]);
    conflict_stage(&fx, Some(&own_commit));
    fail_acceptance(&fx);
    let mut orchestrator = orchestrator(&fx);

    assert_refused(&fx, &mut orchestrator);

    let stage = load_stage(STAGE, &fx.work_dir).unwrap();
    assert_eq!(stage.merge.handbacks, 0);
    assert_eq!(stage.merge.handback_refusal, None);
}

#[test]
fn merge_resolved_with_a_typed_block_and_failing_verification_is_refused() {
    let fx = fixture();
    let mut orchestrator = resolved_stage(&fx);
    fail_acceptance(&fx);
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.status = StageStatus::MergeBlocked;
        stage.merge.block = Some(crate::git::MergeBlock::TargetMoved);
        Ok(())
    })
    .unwrap();

    assert_eq!(
        resolve(&fx, &mut orchestrator),
        Some(LedgerOutcome::Refused)
    );

    let stage = load_stage(STAGE, &fx.work_dir).unwrap();
    assert_eq!(stage.status, StageStatus::MergeBlocked);
    assert_eq!(stage.merge.block, Some(crate::git::MergeBlock::TargetMoved));
    assert_eq!(stage.merge.handback_refusal, None);
}

/// A committed merge that only lacks a review round stays with its live
/// resolver, which can run the reviewer; an open finding needs an edit the
/// resolver cannot commit, so it goes back to a stage session.
#[test]
fn merge_resolved_with_files_due_for_review_is_refused_until_a_finding_is_open() {
    let fx = fixture();
    let mut orchestrator = resolved_stage(&fx);
    std::fs::write(fx.work_dir.join("orchestrator.lock"), "").unwrap();
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.plan_version = 2;
        stage.stage_type = crate::models::stage::StageType::Standard;
        Ok(())
    })
    .unwrap();

    assert_refused(&fx, &mut orchestrator);
    let stage = load_stage(STAGE, &fx.work_dir).unwrap();
    assert_eq!(stage.merge.handbacks, 0);

    write_round_with(&fx, &["wrong"]);
    assert_eq!(
        resolve(&fx, &mut orchestrator),
        Some(LedgerOutcome::Applied)
    );
    let stage = load_stage(STAGE, &fx.work_dir).unwrap();
    assert_eq!(stage.status, StageStatus::Queued);
    assert_eq!(stage.merge.handbacks, 1);
}

/// Files the criteria themselves left due are no early refusal: the criteria
/// ran, and a review of the committed merge cannot clear them, so the stage
/// goes back to a stage session.
#[test]
#[serial_test::serial]
fn merge_resolved_whose_criteria_leave_files_due_is_handed_back() {
    if !crate::process::sandbox_probe::confined_commands_runnable() {
        return;
    }
    let fx = fixture();
    let mut orchestrator = resolved_stage(&fx);
    std::fs::write(fx.work_dir.join("orchestrator.lock"), "").unwrap();
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.plan_version = 2;
        stage.stage_type = crate::models::stage::StageType::Standard;
        stage.acceptance = vec![crate::models::stage::AcceptanceCriterion::Simple(
            "echo late > late.txt".into(),
        )];
        Ok(())
    })
    .unwrap();
    write_round_with(&fx, &[]);

    assert_eq!(
        resolve(&fx, &mut orchestrator),
        Some(LedgerOutcome::Applied)
    );

    let stage = load_stage(STAGE, &fx.work_dir).unwrap();
    assert_eq!(stage.status, StageStatus::Queued);
    let refusal = stage.merge.handback_refusal.unwrap();
    assert!(refusal.contains("late.txt"), "{refusal}");
}

/// A round over the worktree as committed, with one open finding per claim.
fn write_round_with(fx: &Fixture, claims: &[&str]) {
    use crate::models::review::Finding;
    use crate::verify::review::fingerprint;
    use crate::verify::review::store::{self, RecordedFinding, ReviewRound};
    let seen = fingerprint::compute(&worktree_of(fx), "main").unwrap();
    let finding = |claim: &str| Finding {
        severity: "major".to_string(),
        file: "b.txt".to_string(),
        line: 1,
        claim: claim.to_string(),
        scenario: None,
        rule: None,
    };
    let findings = claims
        .iter()
        .enumerate()
        .map(|(index, claim)| RecordedFinding {
            id: store::finding_id(1, index + 1),
            finding: finding(claim),
        });
    let round = ReviewRound {
        version: store::RECORD_VERSION,
        round: 1,
        agent_id: "agent-1".to_string(),
        harvested_at: chrono::Utc::now(),
        fingerprint: seen.value.clone(),
        base: seen.base.clone(),
        behaviour: seen.behaviour.clone(),
        files: seen.files.clone(),
        malformed: None,
        scope: None,
        findings: findings.collect(),
        resolved: Vec::new(),
        unresolved: Vec::new(),
        suggestion_memory_ids: Vec::new(),
    };
    store::write_round(&fx.work_dir, STAGE, &round).unwrap();
}

#[test]
fn merge_resolved_with_failing_verification_stops_a_live_tracked_resolver() {
    let fx = fixture();
    let mut orchestrator = resolved_stage(&fx);
    fail_acceptance(&fx);
    let mut tracked =
        crate::models::session::Session::new_merge(format!("loom/{STAGE}"), "main".to_string());
    tracked.assign_to_stage(STAGE.to_string());
    tracked.status = SessionStatus::Running;
    crate::fs::session_files::save_session(&tracked, &fx.work_dir).unwrap();
    // A start time that never matches reads as a process proven gone once killed.
    let pids = fx.work_dir.join("pids");
    std::fs::create_dir_all(&pids).unwrap();
    std::fs::write(
        pids.join(format!("{}-{}.pid", tracked.tracking_key, tracked.id)),
        format!("{}\n{}\n", std::process::id(), u64::MAX),
    )
    .unwrap();
    orchestrator
        .active_sessions
        .insert(STAGE.to_string(), tracked.clone());

    assert_eq!(
        resolve(&fx, &mut orchestrator),
        Some(LedgerOutcome::Applied)
    );

    let stage = load_stage(STAGE, &fx.work_dir).unwrap();
    assert_eq!(stage.status, StageStatus::Queued);
    let record = crate::fs::session_files::load_session_exact(&fx.work_dir, &tracked.id)
        .unwrap()
        .unwrap();
    assert_eq!(
        record.exit_reason,
        Some(crate::models::session::SessionExitReason::OperatorStop)
    );
}
