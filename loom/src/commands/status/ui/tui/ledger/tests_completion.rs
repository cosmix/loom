use super::cells::activity_cell;
use super::tests::{contains, fixture, make_blocker, make_stage, render_view};
use crate::models::session::SessionType;
use crate::models::stage::StageStatus;
use crate::status::data::{
    ActivityStatus, CompletionBlockerState, SessionExitReason, StageSummary,
};

#[path = "tests_models_contracts.rs"]
mod models_contracts;
#[path = "tests_tokens_contracts.rs"]
mod tokens_contracts;

#[test]
fn blocker_activity_beats_stale_and_incoherent_execution() {
    let mut stage = make_stage("blocked-work", StageStatus::Executing);
    stage.activity_status = ActivityStatus::Stale;
    stage.completion_blocker = Some(make_blocker(
        CompletionBlockerState::Pending,
        "boundary failed",
    ));
    let expected = stage.completion_blocker.as_ref().unwrap().activity_text();
    assert_eq!(activity_cell(&stage, 80).text, expected);

    stage.incoherence = Some("wrong session type".to_owned());
    assert_eq!(activity_cell(&stage, 80).text, expected);
}

#[test]
fn blocked_review_shows_completion_blocker() {
    let mut stage = make_stage("review", StageStatus::NeedsHumanReview);
    stage.completion_blocker = Some(make_blocker(
        CompletionBlockerState::Blocked,
        "still failing",
    ));
    assert_eq!(
        activity_cell(&stage, 80).text,
        stage.completion_blocker.unwrap().activity_text()
    );
}

#[test]
fn requeued_stage_distinguishes_stall_from_context_ceiling() {
    let mut stage = make_stage("retry", StageStatus::Queued);
    stage.outgoing_session_exit_reason = Some(SessionExitReason::Stalled);
    let stalled = activity_cell(&stage, 80).text;
    stage.outgoing_session_exit_reason = Some(SessionExitReason::ContextCeiling);
    let ceiling = activity_cell(&stage, 80).text;
    assert_eq!(
        stalled,
        format!(
            "ready · last: {}",
            SessionExitReason::Stalled.status_label()
        )
    );
    assert_eq!(
        ceiling,
        format!(
            "ready · last: {}",
            SessionExitReason::ContextCeiling.status_label()
        )
    );
    assert_ne!(stalled, ceiling);
}

/// A stage the review round cap parked while its agent session sits idle, so
/// nothing confirms that its writer has gone.
fn parked_behind_an_idle_agent() -> StageSummary {
    let mut stage = make_stage("parked", StageStatus::NeedsHumanReview);
    stage.review_reason = Some("review round limit reached".to_owned());
    stage.session_type = Some(SessionType::Stage);
    stage.session_alive = true;
    stage.review_agent_running = true;
    stage.activity_status = ActivityStatus::Idle;
    let mut blocker = make_blocker(
        CompletionBlockerState::OwnershipUnknown,
        "review round 5 refused",
    );
    blocker.next_action = "confirm session s-1 has exited before reassigning".to_owned();
    stage.completion_blocker = Some(blocker);
    stage
}

#[test]
fn a_blocked_review_with_a_live_agent_says_so_and_puts_approve_after_its_exit() {
    let mut data = fixture();
    data.stages = vec![parked_behind_an_idle_agent()];
    for width in [80, 120, 160] {
        let rows = render_view(&data, width, 40, false);

        assert!(contains(&rows, "agent running"), "{width}: {rows:#?}");
        assert!(!contains(&rows, "awaiting you"), "{width}: {rows:#?}");
        let entry = rows
            .iter()
            .find(|row| row.contains("WRITER UNCONFIRMED"))
            .unwrap();
        assert!(entry.contains("review round 5 refused"), "{width}: {entry}");
        let approve: Vec<usize> = (0..rows.len())
            .filter(|index| rows[*index].contains("--approve"))
            .collect();
        assert_eq!(approve.len(), 1, "{width}: {rows:#?}");
        let when = rows[approve[0] - 1].trim();
        assert!(
            when.starts_with("Once the session has exited"),
            "{width}: {when}"
        );
    }
}
