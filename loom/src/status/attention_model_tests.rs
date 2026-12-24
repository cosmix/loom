use super::*;
use crate::models::failure::{FailureInfo, FailureType};
use crate::models::session::SessionType;
use crate::models::stage::StageStatus;
use crate::status::data::{
    ActivityStatus, CompletionBlockerState, CompletionBlockerSummary, VerdictCompleting,
};

#[path = "blocked_guidance_tests.rs"]
mod blocked_guidance_tests;
#[path = "attention_model_guidance_tests.rs"]
mod guidance_tests;
#[path = "attention_model_review_tests.rs"]
mod review_tests;

fn make_stage_summary(id: &str, status: StageStatus) -> StageSummary {
    StageSummary {
        id: id.to_string(),
        name: id.to_string(),
        status,
        model: "opus".to_string(),
        ..Default::default()
    }
}

#[test]
fn is_contract_phase_follows_the_writer_not_the_session_kind() {
    let mut stage = make_stage_summary("stage", StageStatus::Executing);
    stage.session_type = Some(SessionType::Stage);
    stage.contract_writer = true;
    assert!(is_contract_phase(&stage));

    stage.contract_writer = false;
    assert!(!is_contract_phase(&stage));

    stage.contract_writer = true;
    stage.stage_type = StageType::Knowledge;
    assert!(!is_contract_phase(&stage));

    stage.stage_type = StageType::Standard;
    stage.status = StageStatus::Completed;
    assert!(!is_contract_phase(&stage));
}

fn failure(failure_type: FailureType) -> Option<FailureInfo> {
    Some(FailureInfo {
        failure_type,
        detected_at: chrono::Utc::now(),
        evidence: vec![],
    })
}

/// The single entry `stage` produces.
fn entry_for(stage: StageSummary) -> AttentionEntry {
    let mut entries = attention_entries(&[stage]);
    assert_eq!(entries.len(), 1);
    entries.remove(0)
}

fn guidance(entry: &AttentionEntry) -> (Option<&str>, Option<&str>, bool) {
    (
        entry.command.as_deref(),
        entry.note.as_deref(),
        entry.automatic,
    )
}

fn completion_blocker(state: CompletionBlockerState) -> CompletionBlockerSummary {
    CompletionBlockerSummary {
        state,
        fingerprint: "feedface1234".to_string(),
        failure_code: "sandbox_denied".to_string(),
        summary: Some("sandbox denied execution".to_string()),
        commit: "0123456789ab".to_string(),
        repeat_count: 2,
        first_observed_at: Some("2026-09-14T10:00:00Z".to_string()),
        last_observed_at: Some("2026-09-14T10:01:00Z".to_string()),
        next_action: "fix sandbox access, then retry".to_string(),
    }
}

fn stages_for_all_statuses() -> Vec<StageSummary> {
    let statuses = [
        StageStatus::WaitingForDeps,
        StageStatus::Queued,
        StageStatus::Executing,
        StageStatus::WaitingForInput,
        StageStatus::Blocked,
        StageStatus::Completed,
        StageStatus::NeedsHandoff,
        StageStatus::Skipped,
        StageStatus::MergeConflict,
        StageStatus::CompletedWithFailures,
        StageStatus::MergeBlocked,
        StageStatus::NeedsHumanReview,
        StageStatus::NeedsAdjudication,
    ];
    statuses
        .into_iter()
        .enumerate()
        .map(|(index, status)| make_stage_summary(&format!("stage-{index}"), status))
        .collect()
}

#[test]
fn entries_cover_adjudication_and_input() {
    let mut stages = stages_for_all_statuses();
    stages[12].dispute_count = 2;
    stages[12].judge_heartbeat_secs = Some(30);

    let entries = attention_entries(&stages);
    let details = entries
        .iter()
        .map(|entry| (entry.label, entry.command.as_deref()))
        .collect::<Vec<_>>();

    assert_eq!(
        details,
        vec![
            ("NEEDS INPUT", None),
            ("BLOCKED", Some("loom stage retry stage-4")),
            ("MERGE CONFLICT", None),
            ("ACCEPTANCE FAILED", Some("loom stage retry stage-9")),
            ("MERGE ERROR", None),
            ("NEEDS REVIEW", None),
            ("ADJUDICATING", None),
        ]
    );
    assert!(entries.iter().any(|entry| entry.label == "NEEDS INPUT"));
    assert!(entries.iter().any(|entry| entry.label == "ADJUDICATING"));
    let adjudication = entries
        .iter()
        .find(|entry| entry.label == "ADJUDICATING")
        .expect("adjudication entry");
    assert_eq!(adjudication.dispute_count, Some(2));
    assert_eq!(adjudication.judge_heartbeat_secs, Some(30));
}

#[test]
fn healthy_statuses_need_no_attention() {
    let stages = [
        StageStatus::Executing,
        StageStatus::Completed,
        StageStatus::Queued,
        StageStatus::WaitingForDeps,
        StageStatus::Skipped,
        StageStatus::NeedsHandoff,
    ]
    .into_iter()
    .enumerate()
    .map(|(index, status)| make_stage_summary(&format!("stage-{index}"), status))
    .collect::<Vec<_>>();

    assert!(attention_entries(&stages).is_empty());
}

#[test]
fn cleanup_warning_wins_over_completed_status() {
    let mut stage = make_stage_summary("cleanup-stage", StageStatus::Completed);
    stage.cleanup_warning = Some("could not remove worktree".to_string());
    stage.completion_blocker = Some(completion_blocker(CompletionBlockerState::Blocked));

    let entries = attention_entries(&[stage]);

    assert_eq!(entries[0].label, "CLEANUP FAILED");
    assert_eq!(
        guidance(&entries[0]),
        (Some("loom worktree remove cleanup-stage"), None, false)
    );
    assert!(!entries[0].has_human_review_choices);
}

#[test]
fn skipped_cleanup_warning_requires_inspection_and_explicit_confirmation() {
    let mut stage = make_stage_summary("skipped-stage", StageStatus::Skipped);
    stage.cleanup_warning = Some("could not remove worktree".to_string());

    let entry = entry_for(stage);
    assert_eq!(entry.command, None);
    let note = entry.note.unwrap();
    assert!(note.contains("inspect the worktree and branch"));
    assert!(note.contains(
        "loom worktree remove skipped-stage --force --confirm delete-unmerged-work:skipped-stage"
    ));
}

#[test]
fn a_typed_merge_block_is_automatic_and_names_no_resolver() {
    let mut stage = make_stage_summary("blocked-stage", StageStatus::MergeBlocked);
    stage.merge_block = Some(crate::git::MergeBlock::TargetMoved.to_string());

    let entries = attention_entries(&[stage]);

    assert_eq!(entries[0].label, "MERGE BLOCKED");
    assert_eq!(
        guidance(&entries[0]),
        (
            None,
            Some("the target branch moved while the merge was being prepared; it will be retried; loom retries the merge automatically once that changes"),
            true
        )
    );
}

#[test]
fn overlap_block_requires_operator_and_names_the_path() {
    let mut stage = make_stage_summary("blocked-stage", StageStatus::MergeBlocked);
    stage.merge_block = Some(
        crate::git::MergeBlock::UncommittedOverlap {
            paths: vec!["a.rs".into()],
        }
        .to_string(),
    );
    stage.merge_block_needs_operator = true;

    let entry = entry_for(stage);
    let (_, note, automatic) = guidance(&entry);
    assert!(!automatic);
    assert!(note.unwrap().contains("a.rs"));
    assert!(note
        .unwrap()
        .contains("clear that cause, and loom then retries the merge on its own"));
}

#[test]
fn an_untyped_merge_block_keeps_the_resolver_guidance() {
    let stage = make_stage_summary("blocked-stage", StageStatus::MergeBlocked);

    let entries = attention_entries(&[stage]);

    assert_eq!(entries[0].label, "MERGE ERROR");
    let note = entries[0].note.as_deref().unwrap();
    assert!(note.contains("merge resolver"), "{note}");
}

#[test]
fn executing_pending_blocker_requires_attention() {
    let mut stage = make_stage_summary("writer", StageStatus::Executing);
    stage.completion_blocker = Some(completion_blocker(CompletionBlockerState::Pending));

    let entries = attention_entries(&[stage]);

    assert_eq!(entries[0].label, "COMPLETION PENDING");
}

#[test]
fn blocked_completion_outranks_needs_review() {
    let mut stage = make_stage_summary("writer", StageStatus::NeedsHumanReview);
    stage.completion_blocker = Some(completion_blocker(CompletionBlockerState::Blocked));

    let entries = attention_entries(&[stage]);

    assert_eq!(entries[0].label, "COMPLETION BLOCKED");
}

#[test]
fn unknown_writer_ownership_has_distinct_label() {
    let mut stage = make_stage_summary("writer", StageStatus::NeedsHumanReview);
    stage.completion_blocker = Some(completion_blocker(CompletionBlockerState::OwnershipUnknown));

    let entries = attention_entries(&[stage]);

    assert_eq!(entries[0].label, "WRITER UNCONFIRMED");
}

#[test]
fn stage_without_blocker_keeps_existing_attention_label() {
    let stage = make_stage_summary("writer", StageStatus::NeedsHumanReview);

    let entries = attention_entries(&[stage]);

    assert_eq!(entries[0].label, "NEEDS REVIEW");
}

#[test]
fn failure_labels_are_short_and_stable() {
    assert_eq!(failure_label(&FailureType::TestFailure), "test");
    assert_eq!(failure_label(&FailureType::SandboxSetupFailure), "sandbox");
}

#[test]
fn entries_follow_input_order() {
    let stages = vec![
        make_stage_summary("second", StageStatus::MergeConflict),
        make_stage_summary("first", StageStatus::Blocked),
        make_stage_summary("third", StageStatus::WaitingForInput),
    ];

    let ids = attention_entries(&stages)
        .into_iter()
        .map(|entry| entry.id)
        .collect::<Vec<_>>();

    assert_eq!(ids, ["second", "first", "third"]);
}
