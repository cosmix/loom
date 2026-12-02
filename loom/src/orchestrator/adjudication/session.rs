//! The spawn side of adjudication: what the daemon needs to know to start a
//! session for a dispute, and what the CLI needs to record its verdict.
//!
//! An adjudication session is an ordinary loom session — spawned by the daemon
//! into a terminal with the full tool surface, working in the disputed stage's
//! worktree when it still exists (criteria such as `cargo test` write there)
//! and in the main repository otherwise. Nothing here runs a model itself; the
//! daemon starts the session and observes `verdict.md` appearing on a later
//! tick, the same way merge resolution observes `loom stage merge --resolved`.
//!
//! All of the state that bounds the loop lives on disk, so a daemon restart
//! mid-adjudication neither loses a live session nor resets its budget:
//!
//! * liveness — the session RECORD under `.loom/work/sessions/`, probed through
//!   [`crate::orchestrator::session_registry::live_sessions_for_stage`], the
//!   same helper the stage executor asks before spawning;
//! * budget — `attempts` in the dispute directory, mirroring the on-disk
//!   merge-resolver attempt counter.

use anyhow::{Context, Result};
use chrono::Utc;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::models::dispute::{
    dispute_dir, verdict_file, DisputeRequest, DisputeVerdict, DisputeVerdictRecord,
};
use crate::models::session::{Session, SessionType};
use crate::models::stage::Stage;
use crate::models::worktree::Worktree;
use crate::orchestrator::core::spawn_failure_type;
use crate::orchestrator::terminal::TmuxBackend;

use super::Escalation;

/// Model adjudication sessions run on when `.loom/work/config.toml` names none.
///
/// A `claude --model` argument (an alias such as `opus`, or a full model id),
/// never an API model identifier.
pub const DEFAULT_ADJUDICATION_MODEL: &str = "opus";

/// Adjudication sessions started for a single dispute before the stage
/// escalates to `NeedsHumanReview` instead of being handed another one.
pub const MAX_ADJUDICATION_ATTEMPTS: u32 = 3;

/// Per-dispute spawn counter, written by the daemon alongside `request.md`.
const ATTEMPTS_FILENAME: &str = "attempts";

/// Whether a new adjudication session may be started for this dispute,
/// spending one of its attempts if so.
///
/// `false` means either that a session is already judging the stage — the
/// reason not to start a second one, and one that holds across daemon
/// restarts because it is answered from the session record — or that the
/// dispute has used its budget, in which case an escalation is pushed onto
/// `escalations` so the stage does not wait on a session that will never
/// come.
pub(super) fn claim_session_slot(
    work_dir: &Path,
    stage_id: &str,
    dispute_id: u32,
    escalations: &mut Vec<Escalation>,
) -> Result<bool> {
    match live_adjudication_session(work_dir, stage_id) {
        Ok(Some(session_id)) => {
            tracing::debug!(target: "loom::adjudication", stage = %stage_id, session = %session_id, "adjudication session already live");
            return Ok(false);
        }
        Ok(None) => {}
        Err(error) => {
            tracing::warn!(target: "loom::adjudication", stage = %stage_id, %error,
                "Session ownership is uncertain; deferring adjudication spawn");
            return Ok(false);
        }
    }
    let attempts = checked_attempt_count(work_dir, stage_id, dispute_id)?;
    if attempts >= MAX_ADJUDICATION_ATTEMPTS {
        escalations.push(Escalation::attempt_cap(stage_id, dispute_id, attempts));
        return Ok(false);
    }
    record_attempt(work_dir, stage_id, dispute_id)?;
    Ok(true)
}

/// One dispute the daemon should start an adjudication session for, with
/// everything the signal needs already resolved.
#[derive(Debug, Clone)]
pub struct AdjudicationJob {
    pub stage: Stage,
    pub request: DisputeRequest,
    /// The live plan markdown, so the signal can quote the criterion as the
    /// plan states it.
    pub plan_path: PathBuf,
}

/// An adjudication session the daemon has just started, for the operator-
/// facing line the caller prints.
pub struct StartedAdjudication {
    pub stage_id: String,
    pub dispute_id: u32,
    pub session_id: String,
}

/// What one pass of [`super::AdjudicatorRegistry::start_pending_adjudications`]
/// did, and the escalations it leaves to its caller.
pub struct AdjudicationPass {
    pub started: Vec<StartedAdjudication>,
    /// Stages to hand to a human once their disputing agent is retired; see
    /// [`Escalation`].
    pub escalations: Vec<Escalation>,
}

impl super::AdjudicatorRegistry {
    /// Start an adjudication session for every dispute that needs one, and
    /// return the stages to escalate instead.
    ///
    /// A spawn failure escalates that dispute's stage rather than aborting the
    /// pass: it means no adjudicator can run here at all, and a dispute left
    /// waiting on a session that will never start hangs silently.
    pub fn start_pending_adjudications(
        &self,
        backend: &TmuxBackend,
        work_dir: &Path,
        repo_root: &Path,
    ) -> Result<AdjudicationPass> {
        let super::PendingDisputes {
            jobs,
            mut escalations,
        } = self.disputes_awaiting_session(work_dir)?;
        let mut started = Vec::new();
        for job in jobs {
            match spawn_for(backend, &job, work_dir, repo_root) {
                Ok(session) => started.push(StartedAdjudication {
                    stage_id: job.stage.id,
                    dispute_id: job.request.id,
                    session_id: session.id,
                }),
                Err(error) => {
                    let failure_type = spawn_failure_type(&error);
                    let error = format!("{error:#}");
                    tracing::warn!(
                        target: "loom::adjudication",
                        stage = %job.stage.id,
                        dispute = job.request.id,
                        %error,
                        "could not spawn an adjudication session; escalating the stage",
                    );
                    escalations.push(Escalation::adjudicator_unavailable(
                        &job.stage.id,
                        failure_type,
                        &error,
                    ));
                }
            }
        }
        Ok(AdjudicationPass {
            started,
            escalations,
        })
    }
}

/// Start one adjudication session, briefed by an adjudication signal, in the
/// directory [`judge_cwd`] picks. It never gets a worktree of its own.
///
/// Mirrors the merge-resolution spawn, except that the session is NOT
/// registered in the orchestrator's `active_sessions`: the stage's own agent
/// may still hold that slot, and the monitor's crash reporting is for stage
/// execution, not for a judge whose exit is ordinary. The saved session record
/// is what [`live_adjudication_session`] probes.
fn spawn_for(
    backend: &TmuxBackend,
    job: &AdjudicationJob,
    work_dir: &Path,
    repo_root: &Path,
) -> Result<Session> {
    let session = Session::new_adjudication(&job.stage.id);
    let signal_path = crate::orchestrator::signals::generate_adjudication_signal(
        &session,
        &job.stage,
        &job.request,
        &job.plan_path,
        work_dir,
    )
    .context("Failed to generate adjudication signal")?;

    let cwd = judge_cwd(repo_root, &job.stage);
    let spawned = backend
        .spawn_main_repo_session(
            SessionType::Adjudication,
            &job.stage,
            session,
            &signal_path,
            &cwd,
        )
        .context("Failed to spawn adjudication session")?;

    crate::fs::session_files::save_session(&spawned, work_dir)
        .context("Failed to save the adjudication session record")?;
    Ok(spawned)
}

/// The judge's working directory: the disputed stage's worktree root when it
/// is still on disk, because criteria such as `cargo test` write into the tree
/// they run in; the repository root otherwise.
fn judge_cwd(repo_root: &Path, stage: &Stage) -> PathBuf {
    let worktree =
        Worktree::worktree_path(repo_root, stage.worktree.as_deref().unwrap_or(&stage.id));
    if worktree.is_dir() {
        worktree
    } else {
        repo_root.to_path_buf()
    }
}

/// File name of a judge's draft inside its scratch directory.
pub fn scratch_verdict_file_name(dispute_id: u32) -> String {
    format!("verdict-{dispute_id}.json")
}

/// Where an adjudication session writes its JSON verdict in its sandbox.
/// The file is `$LOOM_SCRATCH_DIR/verdict-<n>.json`.
pub fn scratch_verdict_draft(scratch_dir: &Path, dispute_id: u32) -> PathBuf {
    scratch_dir.join(scratch_verdict_file_name(dispute_id))
}

fn attempts_file(work_dir: &Path, stage_id: &str, dispute_id: u32) -> PathBuf {
    dispute_dir(&work_dir.join("disputes"), stage_id, dispute_id).join(ATTEMPTS_FILENAME)
}

/// How many adjudication sessions this dispute has already been given.
pub fn attempt_count(work_dir: &Path, stage_id: &str, dispute_id: u32) -> u32 {
    // Compatibility accessor for status callers. Lifecycle decisions use the
    // fallible form below; an unknown count is never presented as unspent.
    checked_attempt_count(work_dir, stage_id, dispute_id).unwrap_or(MAX_ADJUDICATION_ATTEMPTS)
}

/// Fallible count for lifecycle decisions; malformed existing state cannot
/// grant another session or be recorded as a fresh attempt.
pub(super) fn checked_attempt_count(
    work_dir: &Path,
    stage_id: &str,
    dispute_id: u32,
) -> Result<u32> {
    Ok(super::counter::read(&attempts_file(
        work_dir, stage_id, dispute_id,
    ))?)
}

/// Count one more adjudication attempt and return the new total.
///
/// Counted when the daemon decides to hand the dispute a session, not when
/// that session succeeds: a spawn that fails escalates the stage (see
/// `Escalation::adjudicator_unavailable`), so the budget only ever has to
/// bound sessions that started and then died without writing a verdict.
pub(super) fn record_attempt(work_dir: &Path, stage_id: &str, dispute_id: u32) -> Result<u32> {
    let path = attempts_file(work_dir, stage_id, dispute_id);
    Ok(super::counter::charge(&path)?)
}

/// The id of a live adjudication session already working on `stage_id`, if any.
///
/// Answered from the session record plus the backend's own liveness probe, so
/// a session started by a previous daemon still counts and a session whose
/// process is gone does not. `NeedsAdjudication -> NeedsAdjudication` is a
/// legal filing transition, so a stage can carry several unanswered disputes
/// at once — but `disputes_awaiting_session` hands out at most one job per
/// stage per pass, so one live session per STAGE is still the right
/// granularity: two adjudicators in the same main repository, judging the
/// same stage at once, is exactly what must not happen.
pub(super) fn live_adjudication_session(work_dir: &Path, stage_id: &str) -> Result<Option<String>> {
    let sessions =
        crate::orchestrator::session_registry::live_sessions_for_stage(work_dir, stage_id)?;
    Ok(sessions
        .into_iter()
        .find(|session| session.session_type == SessionType::Adjudication)
        .map(|session| session.id))
}

/// Write `verdict.md` for a dispute.
///
/// The daemon's `apply_pending_verdicts` picks the record up on its next tick;
/// nothing here touches stage state. `session_id` is the adjudication
/// session's own id, so the daemon knows which session to retire once the
/// verdict is applied.
pub fn persist_verdict(
    work_dir: &Path,
    stage_id: &str,
    dispute_id: u32,
    verdict: &DisputeVerdict,
    model: &str,
    attempt: u32,
    session_id: Option<String>,
) -> Result<()> {
    let path = verdict_file(&work_dir.join("disputes"), stage_id, dispute_id);
    let record = DisputeVerdictRecord {
        id: dispute_id,
        stage_id: stage_id.to_string(),
        verdict: verdict.clone(),
        adjudicator_attempt_count: attempt,
        created_at: Utc::now(),
        model: model.to_string(),
        session_id,
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create {}", parent.display()))?;
    }
    let yaml = crate::yaml::to_string(&record).context("serialize verdict record")?;
    let body = format!("---\n{yaml}---\n\n# Verdict for {stage_id} dispute {dispute_id}\n");
    let parent = path.parent().context("verdict path has no parent")?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)
        .with_context(|| format!("Failed to create temporary verdict in {}", parent.display()))?;
    temporary
        .write_all(body.as_bytes())
        .context("write verdict record")?;
    temporary.persist_noclobber(&path).map_err(|error| {
        if error.error.kind() == std::io::ErrorKind::AlreadyExists {
            anyhow::anyhow!("A verdict for stage '{stage_id}' dispute {dispute_id} has already been recorded; it cannot be replaced.")
        } else {
            anyhow::anyhow!(error.error).context(format!("Failed to publish {}", path.display()))
        }
    })?;
    Ok(())
}

/// Model for adjudication sessions, honouring
/// `.loom/work/config.toml::[adjudication].model` if present.
pub fn resolve_model(work_dir: &Path) -> String {
    let config_path = work_dir.join("config.toml");
    if let Ok(content) = std::fs::read_to_string(&config_path) {
        if let Ok(value) = toml::from_str::<toml::Value>(&content) {
            if let Some(model) = value
                .get("adjudication")
                .and_then(|a| a.get("model"))
                .and_then(|m| m.as_str())
            {
                return model.to_string();
            }
        }
    }
    DEFAULT_ADJUDICATION_MODEL.to_string()
}

/// Read a dispute request straight from disk, for callers outside the daemon
/// (the `loom stage adjudicate` command) that must confirm the dispute exists
/// before a verdict is recorded against it.
pub fn read_request(work_dir: &Path, stage_id: &str, dispute_id: u32) -> Result<DisputeRequest> {
    let path =
        crate::models::dispute::request_file(&work_dir.join("disputes"), stage_id, dispute_id);
    super::scan::read_dispute_request(&path)
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
