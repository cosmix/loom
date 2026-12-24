//! What the status payload carries only for a stage that has stopped: the
//! reason it was blocked, the acceptance criteria an operator can amend, the
//! terminal history of its last tmux session, and whether an agent still runs
//! in a stage parked for review.

use crate::fs::work_dir::WorkDir;
use crate::models::session::Session;
use crate::models::stage::{Stage, StageStatus};
use crate::orchestrator::coherence::live_worker_sessions;
use crate::orchestrator::terminal::tmux::has_history;

use super::resolver::is_live;
use super::HistoryKind;

/// Most acceptance criteria one stage contributes to a payload the whole
/// dashboard shares.
const MAX_CRITERIA: usize = 100;

/// Why a blocked stage was blocked. It is what the guidance for a block quotes
/// (`status::blocked_guidance`); no renderer reads the close reason of any other
/// status, and it runs to `MAX_CLOSE_REASON_CHARS` characters in a payload sent
/// every second, so every other stage carries none.
pub(super) fn blocked_close_reason(stage: &Stage) -> Option<String> {
    if stage.status != StageStatus::Blocked {
        return None;
    }
    stage.close_reason.clone()
}

/// The acceptance criteria of a blocked stage, in the order `loom stage amend
/// --field acceptance --index` counts them from 0. Every other stage carries
/// none: a criterion's position matters to an operator only while the stage is
/// blocked, and the commands run to hundreds of characters.
pub(super) fn blocked_acceptance(stage: &Stage) -> Vec<String> {
    if stage.status != StageStatus::Blocked {
        return Vec::new();
    }
    stage
        .acceptance
        .iter()
        .take(MAX_CRITERIA)
        .map(|criterion| criterion.command().to_owned())
        .collect()
}

/// Whether `stage` is parked for human review while a live agent may still write
/// its tree, by the check `human-review --approve` refuses on
/// ([`live_worker_sessions`]). Records that cannot be read name no agent: the
/// command then says what is wrong with them, and no exit would clear it.
///
/// Approve has reasons to refuse that this does not cover: a native worker and
/// a live merge resolver (`human_review.rs::refuse_live_writer`).
pub(super) fn review_agent_running(stage: &Stage, work_dir: &WorkDir) -> bool {
    stage.status == StageStatus::NeedsHumanReview
        && live_worker_sessions(work_dir.root(), stage).is_ok_and(|live| !live.is_empty())
}

/// The newest tmux session of `stage` that has ended and left a terminal
/// history file. Only the newest ended session is asked: the history of an
/// earlier attempt is not what the stage last showed.
///
/// An adjudication judge's session counts, since the judge is what the stage's
/// terminal showed last when it ran last.
///
/// The session id and the kind of its file are resolved together: a session that
/// ran fullscreen left its last screen, any other its scrollback.
pub(super) fn terminal_history(
    stage: &Stage,
    sessions: &[Session],
    work_dir: &WorkDir,
) -> Option<(String, HistoryKind)> {
    let latest = sessions
        .iter()
        .filter(|session| {
            session.stage_id.as_deref() == Some(stage.id.as_str()) && !is_live(session)
        })
        .max_by_key(|session| session.created_at)?;
    let kind = if latest.fullscreen_seen {
        HistoryKind::LastScreen
    } else {
        HistoryKind::History
    };
    has_history(work_dir.root(), &latest.id).then(|| (latest.id.clone(), kind))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::session::{SessionStatus, SessionType};
    use crate::models::stage::AcceptanceCriterion;
    use crate::orchestrator::terminal::tmux::write_history;
    use chrono::{Duration, Utc};
    use tempfile::TempDir;

    fn terminal_history_session(
        stage: &Stage,
        sessions: &[Session],
        work_dir: &WorkDir,
    ) -> Option<String> {
        terminal_history(stage, sessions, work_dir).map(|(session, _)| session)
    }

    fn work_dir() -> (TempDir, WorkDir) {
        let temp = TempDir::new().unwrap();
        let work = WorkDir::new(temp.path()).unwrap();
        work.initialize().unwrap();
        (temp, work)
    }

    fn ended_session(stage_id: &str, age_secs: i64) -> Session {
        let mut session = Session::new();
        session.assign_to_stage(stage_id.to_string());
        session.status = SessionStatus::Completed;
        session.created_at = Utc::now() - Duration::seconds(age_secs);
        session
    }

    fn stage(status: StageStatus) -> Stage {
        let mut stage = Stage::new("server".to_string(), None);
        stage.id = "server".to_string();
        stage.status = status;
        stage.acceptance = vec![
            AcceptanceCriterion::Simple("cargo build".to_string()),
            AcceptanceCriterion::Simple("cargo test".to_string()),
        ];
        stage
    }

    #[test]
    fn only_a_blocked_stage_carries_its_close_reason() {
        let mut blocked = stage(StageStatus::Blocked);
        blocked.close_reason = Some("needs a decision".to_string());
        assert_eq!(
            blocked_close_reason(&blocked).as_deref(),
            Some("needs a decision")
        );
        for status in [
            StageStatus::Skipped,
            StageStatus::Completed,
            StageStatus::CompletedWithFailures,
            StageStatus::NeedsHumanReview,
        ] {
            blocked.status = status;
            assert_eq!(blocked_close_reason(&blocked), None);
        }
    }

    #[test]
    fn a_blocked_stage_lists_its_criteria_in_amend_order() {
        assert_eq!(
            blocked_acceptance(&stage(StageStatus::Blocked)),
            ["cargo build", "cargo test"]
        );
    }

    #[test]
    fn a_stage_that_is_not_blocked_lists_no_criteria() {
        assert!(blocked_acceptance(&stage(StageStatus::Executing)).is_empty());
    }

    #[test]
    fn the_criteria_list_is_bounded() {
        let mut long = stage(StageStatus::Blocked);
        long.acceptance = (0..MAX_CRITERIA + 20)
            .map(|index| AcceptanceCriterion::Simple(format!("check {index}")))
            .collect();

        assert_eq!(blocked_acceptance(&long).len(), MAX_CRITERIA);
    }

    #[test]
    fn the_newest_ended_session_with_a_history_file_is_named() {
        let (_temp, work) = work_dir();
        let older = ended_session("server", 600);
        let newer = ended_session("server", 60);
        write_history(work.root(), &older.id, b"old").unwrap();
        write_history(work.root(), &newer.id, b"new").unwrap();

        let named =
            terminal_history_session(&stage(StageStatus::Blocked), &[older, newer.clone()], &work);

        assert_eq!(named, Some(newer.id));
    }

    #[test]
    fn a_newest_session_without_a_file_names_nothing() {
        let (_temp, work) = work_dir();
        let older = ended_session("server", 600);
        let newer = ended_session("server", 60);
        write_history(work.root(), &older.id, b"old").unwrap();

        assert_eq!(
            terminal_history_session(&stage(StageStatus::Blocked), &[older, newer], &work),
            None
        );
    }

    #[test]
    fn other_stages_are_not_named() {
        let (_temp, work) = work_dir();
        let elsewhere = ended_session("client", 60);
        write_history(work.root(), &elsewhere.id, b"screen").unwrap();

        assert_eq!(
            terminal_history_session(&stage(StageStatus::Blocked), &[elsewhere], &work),
            None
        );
    }

    #[test]
    fn a_judge_that_ended_last_is_named() {
        let (_temp, work) = work_dir();
        let worker = ended_session("server", 600);
        let mut judge = ended_session("server", 60);
        judge.session_type = SessionType::Adjudication;
        write_history(work.root(), &worker.id, b"worker").unwrap();
        write_history(work.root(), &judge.id, b"judge").unwrap();

        let named = terminal_history_session(
            &stage(StageStatus::NeedsAdjudication),
            &[worker, judge.clone()],
            &work,
        );

        assert_eq!(named, Some(judge.id));
    }

    #[test]
    fn the_kind_follows_whether_the_named_session_ran_fullscreen() {
        let (_temp, work) = work_dir();
        let ordinary = ended_session("server", 600);
        let mut fullscreen = ended_session("server", 60);
        fullscreen.fullscreen_seen = true;
        write_history(work.root(), &ordinary.id, b"scrollback").unwrap();
        write_history(work.root(), &fullscreen.id, b"last screen").unwrap();
        let blocked = stage(StageStatus::Blocked);

        assert_eq!(
            terminal_history(&blocked, std::slice::from_ref(&ordinary), &work),
            Some((ordinary.id.clone(), HistoryKind::History))
        );
        assert_eq!(
            terminal_history(&blocked, &[ordinary, fullscreen.clone()], &work),
            Some((fullscreen.id, HistoryKind::LastScreen))
        );
    }
}
