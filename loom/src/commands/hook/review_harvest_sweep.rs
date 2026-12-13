//! Fallback for reviewers whose `SubagentStop` never arrived.
//!
//! Run the sweep only in client processes. The daemon computes the change
//! fingerprint that harvest requests, so a sweep in the daemon would call itself.
//! A harvest computes that fingerprint before it can answer `Duplicate`, so a
//! reviewer with a round since its latest start is not harvested again.

use std::path::Path;

use anyhow::{Context, Result};

use super::{harvest, work_dir_from_env, HarvestInput};
use crate::subagent_lifecycle::claude_running::{
    started_workers, worker_handed_back, StartedWorker,
};
use crate::validation::validate_id;
use crate::verify::review::gate::REVIEWER_AGENT_TYPE;
use crate::verify::review::store::{self, ReviewRound};

#[cfg(test)]
#[path = "review_harvest_sweep_tests.rs"]
mod tests;

/// Whether `worker`'s report is recorded: a round of its agent harvested at or
/// after its latest start. A woken reviewer starts again, so an earlier round
/// does not cover it.
pub(crate) fn recorded_since_start(rounds: &[ReviewRound], worker: &StartedWorker) -> bool {
    rounds
        .iter()
        .any(|round| round.agent_id == worker.agent_id && round.harvested_at >= worker.started)
}

pub(crate) fn sweep_handed_back_reviewers(work_dir: &Path, stage_id: &str, loom_session_id: &str) {
    // A store that cannot be read cannot take a round either.
    let Ok(rounds) = store::load_rounds(work_dir, stage_id) else {
        return;
    };
    for worker in started_workers(work_dir, stage_id, loom_session_id) {
        if worker.agent_type != REVIEWER_AGENT_TYPE
            || recorded_since_start(&rounds, &worker)
            || !worker_handed_back(&worker)
        {
            continue;
        }
        let Some(transcript_path) = worker.transcript else {
            continue;
        };
        let input = HarvestInput {
            stage_id: stage_id.to_owned(),
            session_id: worker.parent_session_id.clone(),
            agent_id: worker.agent_id.clone(),
            transcript_path,
        };
        if let Err(error) = harvest(work_dir, &input) {
            tracing::debug!(stage_id, agent_id = %input.agent_id, %error, "review sweep failed");
        }
    }
}

/// `loom hook review-sweep`: the sweep for the stage and session the hook
/// environment names. `subagent-start.sh` runs it before a new worker's first
/// turn, while the tree can still match the one a dropped report reviewed.
pub fn review_sweep() -> Result<()> {
    let stage_id = std::env::var("LOOM_STAGE_ID").context("LOOM_STAGE_ID is unset")?;
    let session_id = std::env::var("LOOM_SESSION_ID").context("LOOM_SESSION_ID is unset")?;
    validate_id(&stage_id).context("invalid stage id")?;
    sweep_handed_back_reviewers(&work_dir_from_env()?, &stage_id, &session_id);
    Ok(())
}
