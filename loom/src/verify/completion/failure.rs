use std::fmt;

#[derive(Debug)]
pub(crate) enum CompletionFailure {
    AcceptanceFailed { stage_id: String, failed: String },
    GoalBackwardFailed { stage_id: String, gaps: String },
}

impl CompletionFailure {
    pub(crate) fn find(error: &anyhow::Error) -> Option<&Self> {
        error.chain().find_map(|cause| cause.downcast_ref::<Self>())
    }
}

impl fmt::Display for CompletionFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AcceptanceFailed { stage_id, failed } => {
                write!(
                    f,
                    "Acceptance criteria failed for stage '{stage_id}': {failed}"
                )
            }
            Self::GoalBackwardFailed { stage_id, gaps } => {
                write!(
                    f,
                    "Goal-backward verification failed for stage '{stage_id}'{gaps}"
                )
            }
        }
    }
}

impl std::error::Error for CompletionFailure {}

#[cfg(test)]
mod tests {
    use super::CompletionFailure;
    use crate::verify::goal_backward::gap_labels::goal_gap_ids;

    #[test]
    fn acceptance_failure_keeps_its_message() {
        let failure = CompletionFailure::AcceptanceFailed {
            stage_id: "s1".into(),
            failed: "cargo test".into(),
        };
        assert_eq!(
            failure.to_string(),
            "Acceptance criteria failed for stage 's1': cargo test"
        );
    }

    #[test]
    fn goal_backward_failure_keeps_its_message_and_labels() {
        let failure = CompletionFailure::GoalBackwardFailed {
            stage_id: "s1".into(),
            gaps: ": [artifact 1] x; [wiring 2] y".into(),
        };
        let message = failure.to_string();
        assert_eq!(
            message,
            "Goal-backward verification failed for stage 's1': [artifact 1] x; [wiring 2] y"
        );
        assert_eq!(goal_gap_ids(&message), vec!["artifact-1", "wiring-2"]);
    }
}
