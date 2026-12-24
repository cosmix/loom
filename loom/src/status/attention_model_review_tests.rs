//! A stage parked for human review while an agent still works on it: approve is
//! refused until that agent exits, so no view may offer it as the next step.
use super::*;

/// A parked stage whose own agent session is alive.
fn parked_with_live_agent() -> StageSummary {
    let mut stage = make_stage_summary("verify", StageStatus::NeedsHumanReview);
    stage.review_reason = Some("review round limit reached".to_string());
    stage.review_agent_running = true;
    stage
}

fn assert_waits_for_the_agent(entry: &AttentionEntry) {
    assert!(!entry.has_human_review_choices);
    assert!(!entry.automatic);
    assert_eq!(
        entry.command.as_deref(),
        Some("loom stage human-review verify --approve")
    );
    let when = entry.command_when.as_deref().unwrap();
    assert!(when.starts_with("the session has exited"), "{when}");
    let commands: Vec<&str> = entry
        .alternatives
        .iter()
        .map(|alternative| alternative.command.as_str())
        .collect();
    assert_eq!(
        commands,
        [
            "loom stage human-review verify --force-complete",
            "loom stage human-review verify --reject \"<reason>\"",
        ]
    );
}

#[test]
fn a_live_agent_makes_approve_wait_for_its_exit() {
    let entry = entry_for(parked_with_live_agent());

    assert_eq!(entry.label, "NEEDS REVIEW");
    assert_eq!(entry.reason.as_deref(), Some("review round limit reached"));
    assert_waits_for_the_agent(&entry);
}

#[test]
fn the_note_says_the_agent_runs_before_what_to_do_about_it() {
    let entry = entry_for(parked_with_live_agent());
    let note = entry.note.unwrap();

    let positions: Vec<usize> = [
        "still running",
        "approve is refused until it exits",
        "Let it finish",
        "loom attach verify",
        "web terminal",
    ]
    .iter()
    .map(|part| note.find(part).unwrap_or_else(|| panic!("{part}: {note}")))
    .collect();
    assert!(positions.is_sorted(), "{positions:?}: {note}");
}

/// `session_alive` only says that some process has the pid.
#[test]
fn a_pid_in_use_without_a_running_agent_leaves_the_three_choices() {
    let mut stage = parked_with_live_agent();
    stage.review_agent_running = false;
    stage.session_type = Some(SessionType::Stage);
    stage.session_alive = true;

    let entry = entry_for(stage);

    assert!(entry.has_human_review_choices);
    assert_eq!(guidance(&entry), (None, None, false));
    assert!(entry.alternatives.is_empty());
}

#[test]
fn a_completion_blocker_waits_for_a_live_agent_in_both_parked_states() {
    for state in [
        CompletionBlockerState::Blocked,
        CompletionBlockerState::OwnershipUnknown,
    ] {
        let mut stage = parked_with_live_agent();
        stage.completion_blocker = Some(completion_blocker(state));

        let entry = entry_for(stage);

        assert!(entry.completion_blocker.is_some());
        assert_eq!(entry.reason.as_deref(), Some("sandbox denied execution"));
        assert_waits_for_the_agent(&entry);
        assert!(entry.note.unwrap().contains("still running"));
    }
}

#[test]
fn the_running_agent_survives_the_daemon_wire() {
    let sent = serde_json::to_string(&parked_with_live_agent()).unwrap();
    let received: StageSummary = serde_json::from_str(&sent).unwrap();

    assert_waits_for_the_agent(&entry_for(received));
}
