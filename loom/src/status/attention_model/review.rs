//! Guidance for a stage parked for human review while an agent still works on
//! it. `human-review --approve` refuses until that agent has exited, so the
//! entry says to wait for the exit first.

use super::{human_review_choices, Alternative, Guidance};
use crate::status::data::StageSummary;

/// What to do about a parked stage whose agent still runs; `None` when none does.
/// The note stays short enough for the TUI panel to show it whole at 80 columns.
pub(super) fn live_review_guidance(stage: &StageSummary) -> Option<Guidance> {
    if !stage.review_agent_running {
        return None;
    }
    let id = &stage.id;
    let [(approve, _), (force_complete, _), (reject, _)] = human_review_choices(id);
    Some(Guidance {
        command_when: Some(
            "the session has exited, to queue a fresh one with fresh fix attempts".to_string(),
        ),
        alternatives: vec![
            Alternative::new(
                "the committed work is enough as it stands (skips acceptance and completes the \
                 stage while the agent may still be committing; uncommitted and later work is \
                 left out)",
                force_complete,
            ),
            Alternative::new(
                "the work should stop (blocks the stage, and the daemon stops the agent)",
                reject,
            ),
        ],
        note: Some(format!(
            "the stage's agent is still running; approve is refused until it exits. Let it \
             finish, then end it from loom attach {id} or the stage's web terminal"
        )),
        ..Guidance::run(approve)
    })
}
