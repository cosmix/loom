//! The one way out of `NeedsAdjudication` that keeps the disputing session:
//! the daemon resumes a session that waited for its verdict
//! (`loom stage verdict --wait`) instead of retiring it and queueing a fresh
//! one. `try_mark_executing` refuses this edge, so adoption and spawning can
//! never take it.

use anyhow::{ensure, Result};

use super::{Stage, StageStatus};

impl Stage {
    /// NeedsAdjudication -> Executing for a session that waited for its verdict; the only
    /// caller of that edge. Refuses any other status and a stage that does not name
    /// `session_id`. Starts no new attempt and keeps `started_at`.
    pub fn resume_from_verdict(&mut self, session_id: &str) -> Result<()> {
        ensure!(
            self.status == StageStatus::NeedsAdjudication,
            "stage '{}' is {}, not awaiting adjudication; only a stage awaiting its verdict resumes",
            self.id,
            self.status
        );
        ensure!(
            self.session.as_deref() == Some(session_id),
            "stage '{}' names session '{}', not '{session_id}'; only the waiting session resumes",
            self.id,
            self.session.as_deref().unwrap_or("none")
        );
        self.try_transition(StageStatus::Executing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, Utc};

    fn waiting_stage(session: Option<&str>) -> Stage {
        let mut stage = Stage::new("disputed".to_string(), None);
        stage.status = StageStatus::NeedsAdjudication;
        stage.session = session.map(str::to_string);
        stage
    }

    #[test]
    fn resumes_the_named_session_without_a_new_attempt() {
        let mut stage = waiting_stage(Some("session-a"));
        let started = Utc::now() - Duration::hours(1);
        let attempt = Utc::now() - Duration::minutes(10);
        stage.started_at = Some(started);
        stage.attempt_started_at = Some(attempt);
        stage.execution_secs = Some(42);

        stage.resume_from_verdict("session-a").unwrap();

        assert_eq!(stage.status, StageStatus::Executing);
        assert_eq!(stage.session.as_deref(), Some("session-a"));
        assert_eq!(stage.started_at, Some(started));
        assert_eq!(stage.attempt_started_at, Some(attempt));
        assert_eq!(stage.execution_secs, Some(42));
    }

    #[test]
    fn refuses_another_session() {
        let mut stage = waiting_stage(Some("session-a"));

        assert!(stage.resume_from_verdict("session-b").is_err());
        assert_eq!(stage.status, StageStatus::NeedsAdjudication);
    }

    #[test]
    fn refuses_a_stage_without_a_session() {
        let mut stage = waiting_stage(None);

        assert!(stage.resume_from_verdict("session-a").is_err());
        assert_eq!(stage.status, StageStatus::NeedsAdjudication);
    }

    #[test]
    fn refuses_a_queued_stage() {
        let mut stage = waiting_stage(Some("session-a"));
        stage.status = StageStatus::Queued;

        assert!(stage.resume_from_verdict("session-a").is_err());
        assert_eq!(stage.status, StageStatus::Queued);
    }

    #[test]
    fn try_mark_executing_refuses_a_stage_in_adjudication() {
        let mut stage = waiting_stage(Some("session-a"));

        let error = stage.try_mark_executing().unwrap_err();

        assert!(
            format!("{error:#}").contains("resume_from_verdict"),
            "{error:#}"
        );
        assert_eq!(stage.status, StageStatus::NeedsAdjudication);
    }
}
