//! Reads Claude lifecycle journals and native worker invocation records for each poll.

use std::path::PathBuf;
use std::time::Duration;

use crate::commands::hook::review_harvest::sweep_handed_back_reviewers;
use crate::subagent_lifecycle::{WorkerIdentity, WorkerOutcome};
use crate::verify::review::gate::REVIEWER_AGENT_TYPE;

use super::engine::EvidenceSource;
use super::model::{BoundWorker, WaitIdentity, WorkerKind};
use super::{native, stall};

/// Filesystem-backed lifecycle evidence reader.
pub struct LifecycleEvidence {
    /// Loom work directory containing lifecycle journals.
    pub work_dir: PathBuf,
    /// How long a worker may make no observable progress before it counts as
    /// hung. Only ever consulted for a worker the journal still calls active.
    pub stall_budget: Duration,
}

impl EvidenceSource for LifecycleEvidence {
    fn poll(&self, workers: &[BoundWorker]) -> Vec<(WorkerOutcome, bool)> {
        let index = std::cell::OnceCell::new();
        workers
            .iter()
            .map(|worker| {
                if worker.worker.kind != WorkerKind::Claude {
                    return self.native_poll(worker);
                }
                let outcome =
                    match index.get_or_init(|| crate::subagent_lifecycle::replay(&self.work_dir)) {
                        Ok(index) => self.outcome_from_index(worker, index),
                        Err(error) => {
                            WorkerOutcome::Unknown(format!("lifecycle replay failed: {error:#}"))
                        }
                    };
                (outcome, false)
            })
            .collect()
    }
}

impl LifecycleEvidence {
    /// When the wait ends, if it bound a reviewer, record once the review round
    /// of every reviewer of the session that handed back, bound or not.
    pub(super) fn sweep_reviews(&self, identity: &WaitIdentity) {
        if identity.workers.iter().any(|worker| {
            matches!(
                &worker.lifecycle_identity,
                Some(WorkerIdentity::ClaudeSubagent { agent_type, .. })
                    if agent_type == REVIEWER_AGENT_TYPE
            )
        }) {
            sweep_handed_back_reviewers(
                &self.work_dir,
                &identity.stage_id,
                &identity.loom_session_id,
            );
        }
    }

    /// A native worker is read from its own record, never the lifecycle
    /// journal. Every native `Unknown` is final: nothing later changes it, so
    /// the wait ends with exit 5 instead of holding to its deadline.
    fn native_poll(&self, worker: &BoundWorker) -> (WorkerOutcome, bool) {
        let outcome = match native::state_of(&self.work_dir, worker) {
            Ok(state) => native::outcome_for(&state, chrono::Utc::now(), self.stall_budget),
            Err(reason) => WorkerOutcome::Unknown(reason),
        };
        let settled = matches!(outcome, WorkerOutcome::Unknown(_));
        (outcome, settled)
    }

    /// For an `Active` worker, `detect` returns `Succeeded` when its transcript
    /// records a terminal handback.
    fn outcome_from_index(
        &self,
        worker: &BoundWorker,
        index: &crate::subagent_lifecycle::LifecycleIndex,
    ) -> WorkerOutcome {
        let outcome = self.claude_from_index(worker, index);
        match outcome {
            WorkerOutcome::Active => stall::detect(worker, &self.work_dir, self.stall_budget)
                .unwrap_or(WorkerOutcome::Active),
            outcome => outcome,
        }
    }

    fn claude_from_index(
        &self,
        worker: &BoundWorker,
        index: &crate::subagent_lifecycle::LifecycleIndex,
    ) -> WorkerOutcome {
        let Some(identity) = worker.lifecycle_identity.as_ref() else {
            return WorkerOutcome::Unknown("worker has no lifecycle identity".into());
        };
        match identity {
            WorkerIdentity::ClaudeSubagent {
                stage_id,
                loom_session_id,
                parent_session_id,
                agent_id,
                transcript_path,
                ..
            } => {
                let outcome = index.claude_outcome(
                    stage_id,
                    loom_session_id,
                    parent_session_id,
                    agent_id,
                    transcript_path,
                );
                if matches!(
                    &outcome,
                    WorkerOutcome::Unknown(reason) if reason == "no matching lifecycle evidence"
                ) && missing_or_idle_claude_evidence(index, identity)
                {
                    WorkerOutcome::Active
                } else {
                    outcome
                }
            }
            WorkerIdentity::ClaudeTeammate { .. } => index.outcome(identity),
        }
    }
}

fn missing_or_idle_claude_evidence(
    index: &crate::subagent_lifecycle::LifecycleIndex,
    expected: &WorkerIdentity,
) -> bool {
    let WorkerIdentity::ClaudeSubagent {
        stage_id,
        loom_session_id,
        parent_session_id,
        agent_id,
        ..
    } = expected
    else {
        return false;
    };
    let records = match index.stage_records(stage_id) {
        Ok(records) => records,
        Err(_) => return false,
    };
    records.iter().all(|record| match &record.identity {
        WorkerIdentity::ClaudeSubagent { agent_id: seen, .. } => seen != agent_id,
        WorkerIdentity::ClaudeTeammate {
            stage_id: stage,
            loom_session_id: loom,
            parent_session_id: parent,
            teammate_name,
            ..
        } if teammate_name == agent_id => {
            stage == stage_id
                && loom == loom_session_id
                && parent == parent_session_id
                && index.outcome(&record.identity) == WorkerOutcome::Active
        }
        _ => true,
    })
}

#[cfg(test)]
#[path = "evidence_sweep_tests.rs"]
mod sweep_tests;
