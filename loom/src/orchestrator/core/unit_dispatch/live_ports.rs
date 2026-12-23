//! The ports of the running daemon.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};

use super::ports::{ClaudeWorker, NativeStart, SubmitAnswer, UnitPorts};
use crate::fs::{session_files::load_session_exact, stage_store::load_stage, work_dir::WorkDir};
use crate::git::worktree::{stage_worktree_path, WorktreeGit};
use crate::host_verify::test_jobs::{self, RefusalKind, TestRequest, TestResult, TestSubmission};
use crate::models::stage::units::UnitSpec;
use crate::models::stage::{Implementer, Implementers, Stage};
use crate::native_worker::admission::{self, AdmissionOutcome, UnitStart};
use crate::native_worker::model::{CancelRequest, NativeUnitState};
use crate::native_worker::{index, store};
use crate::orchestrator::busy::{self, BusyOp};
use crate::orchestrator::{coherence::contract_writer_runs, tick::Phase};
use crate::plan::regenerated::from_root;
use crate::quota::{self, QuotaSnapshot};
use crate::stage_service::observer::stage_worktree_and_target;
use crate::subagent_lifecycle::claude_running;
use crate::unit_claims;
use crate::units::admission::{
    self as unit_admission, AdmissionState, Ceilings, ProviderAdmission, TickFacts,
};
use crate::units::bind::{self, BindReport};
use crate::units::place::{self, PlaceInput, PlaceView, Placement, ProviderView};
use crate::units::queue::{QueueEntry, UnitQueue, Worker};
use crate::units::throttle::{self, ClaudeRead};
use crate::units::{attempt, lane, token};
use crate::verify::contracts::{changes, harness_matches, store::load_freeze};
use crate::verify::review::{
    coverage::{self, Coverage, DueReason, Exempt},
    fingerprint,
    store::load_rounds,
};

/// The ports of the running daemon.
pub(super) struct LivePorts {
    work_dir: PathBuf,
}

impl LivePorts {
    pub(super) fn new(work_dir: &Path) -> Self {
        Self {
            work_dir: work_dir.to_path_buf(),
        }
    }
}

impl UnitPorts for LivePorts {
    fn held_units(&self, work_dir: &Path, stage_id: &str) -> Result<HashSet<String>> {
        let Some(claims) = unit_claims::load(work_dir, stage_id)? else {
            return Ok(HashSet::new());
        };
        let stage = load_stage(stage_id, work_dir)?;
        Ok(stage
            .unit_record
            .units
            .into_iter()
            .map(|unit| unit.id)
            .filter(|id| claims.is_held(id))
            .collect())
    }

    fn effective_units(&self, work_dir: &Path, stage: &Stage) -> Result<Vec<UnitSpec>> {
        unit_claims::effective_units(work_dir, stage)
    }

    fn bind_starts(
        &self,
        work_dir: &Path,
        stage_id: &str,
        session_id: &str,
        queue: &UnitQueue,
        now: DateTime<Utc>,
    ) -> Result<BindReport> {
        bind::bind_starts(work_dir, stage_id, session_id, queue, now)
    }

    fn apply_report(&self, queue: &mut UnitQueue, report: &BindReport) {
        bind::apply_report(queue, report);
    }

    fn give_back(&self, work_dir: &Path, stage_id: &str, unit_id: &str) -> Result<bool> {
        token::give_back(work_dir, stage_id, unit_id)
    }

    fn claimed_at(
        &self,
        work_dir: &Path,
        stage_id: &str,
        unit_id: &str,
    ) -> Result<Option<DateTime<Utc>>> {
        token::claimed_at(work_dir, stage_id, unit_id)
    }

    fn claude_worker(
        &self,
        work_dir: &Path,
        stage_id: &str,
        session_id: &str,
        agent_id: &str,
    ) -> Option<ClaudeWorker> {
        let worker = claude_running::started_workers(work_dir, stage_id, session_id)
            .into_iter()
            .find(|worker| worker.agent_id == agent_id)?;
        let transcript = claude_running::proven_transcript(&worker)?.to_path_buf();
        Some(ClaudeWorker {
            transcript,
            parent_session_id: worker.parent_session_id,
        })
    }

    fn claude_rows(
        &self,
        worker: &ClaudeWorker,
        agent_id: &str,
        offset: u64,
    ) -> Result<ClaudeRead> {
        throttle::claude_rows(
            &worker.transcript,
            &worker.parent_session_id,
            agent_id,
            offset,
        )
    }

    fn native_unit(
        &self,
        work_dir: &Path,
        stage_id: &str,
        invocation_id: &str,
    ) -> Result<Option<(NativeUnitState, Option<CancelRequest>)>> {
        let Some(state) = index::invocation_state(work_dir, stage_id, invocation_id)? else {
            return Ok(None);
        };
        // An unread cancel request would settle the end as if there were none.
        let dir = store::invocation_dir(work_dir, stage_id, invocation_id);
        Ok(Some((state, store::read_cancel(&dir)?)))
    }

    fn report_tail(
        &self,
        work_dir: &Path,
        stage_id: &str,
        session_id: &str,
        entry: &QueueEntry,
    ) -> Option<String> {
        match entry.worker.as_ref()? {
            Worker::Native { invocation_id } => {
                attempt::native_report_tail(work_dir, stage_id, invocation_id)
            }
            Worker::Claude { agent_id } => {
                let worker = self.claude_worker(work_dir, stage_id, session_id, agent_id)?;
                attempt::claude_report_tail(&worker.transcript)
            }
            Worker::Unbound { .. } => None,
        }
    }

    fn native_since(
        &self,
        work_dir: &Path,
        stage_id: &str,
        unit_id: &str,
        since: DateTime<Utc>,
    ) -> Result<Option<String>> {
        Ok(index::unit_state(work_dir, stage_id, unit_id)?
            .filter(|state| state.manifest.created_at >= since)
            .map(|state| state.manifest.invocation_id))
    }

    fn submit_test(
        &self,
        work_dir: &Path,
        job_id: &str,
        request: TestRequest,
    ) -> Result<SubmitAnswer> {
        test_jobs::submit_as(work_dir, &request, job_id).map(submit_answer)
    }

    fn load_test(
        &self,
        work_dir: &Path,
        stage_id: &str,
        job_id: &str,
    ) -> Result<Option<TestResult>> {
        test_jobs::load_result(work_dir, stage_id, job_id)
    }

    fn test_log_tail(
        &self,
        work_dir: &Path,
        stage_id: &str,
        job_id: &str,
        _result: &TestResult,
        limit: usize,
    ) -> Result<String> {
        test_jobs::read_log_tail(work_dir, stage_id, job_id, limit)
    }

    fn test_streams(
        &self,
        work_dir: &Path,
        stage_id: &str,
        job_id: &str,
    ) -> Result<Option<(String, String)>> {
        Ok(test_jobs::load_streams(work_dir, stage_id, job_id)?
            .map(|streams| (streams.stdout, streams.stderr)))
    }

    fn due_files(&self, work_dir: &Path, stage: &Stage) -> Result<Vec<String>> {
        review_due_files(work_dir, stage)
    }

    fn family_record(
        &self,
        work_dir: &Path,
        stage: &Stage,
        entry: &QueueEntry,
        changed: &[String],
    ) -> Option<String> {
        let first_start = entry
            .attempts
            .iter()
            .filter_map(|attempt| attempt.started_at)
            .chain(entry.started_at)
            .min()?;
        // The index lists readable invocations newest first.
        let records: Vec<_> = index::stage_units(work_dir, &stage.id)
            .into_iter()
            .rev()
            .filter_map(Result::ok)
            .filter(|state| {
                state.manifest.unit_id == entry.id && state.manifest.created_at >= first_start
            })
            .filter_map(|state| index::family_record(work_dir, &state, changed))
            .collect();
        (!records.is_empty()).then(|| records.join("\n\n"))
    }

    fn changed_paths(&self, work_dir: &Path, stage: &Stage) -> Result<Vec<String>> {
        changed_source_paths(work_dir, stage)
    }

    fn admit_unit(
        &self,
        work_dir: &Path,
        stage: &Stage,
        unit: &NativeStart,
    ) -> Result<AdmissionOutcome, String> {
        let provider = lane::native_provider(unit.provider)
            .ok_or_else(|| format!("{} is not a native provider", unit.provider))?;
        admission::admit_unit(
            work_dir,
            stage,
            &UnitStart {
                unit_id: unit.unit_id.clone(),
                provider,
                model: unit.model.clone(),
                effort: unit.effort.clone(),
                brief: unit.brief.clone(),
                shown_brief_path: unit.shown_brief_path.clone(),
                owner_session_id: unit.owner_session_id.clone(),
            },
        )
    }

    fn contract_writer_out(&self, work_dir: &Path, stage: &Stage) -> bool {
        let session = stage.unit_record.contract_session.as_deref();
        session.is_some_and(|id| {
            // A record that cannot be read counts as out, as in `test_jobs`.
            load_session_exact(work_dir, id).map_or(true, |found| {
                found.is_some_and(|session| contract_writer_runs(&session))
            })
        })
    }

    fn lanes_available(&self) -> (bool, bool) {
        let codex = busy::while_busy(
            &self.work_dir,
            Phase::Spawning,
            BusyOp::CodexLaneProbe,
            "codex",
            crate::codex::codex_lane,
        );
        let agy = busy::while_busy(
            &self.work_dir,
            Phase::Spawning,
            BusyOp::AgyLaneProbe,
            "agy",
            crate::agy::lane::agy_lane,
        );
        (
            codex == crate::codex::CodexLane::Native,
            agy == crate::agy::lane::AgyLane::Native,
        )
    }

    fn quota(&self, work_dir: &Path) -> QuotaSnapshot {
        quota::read_snapshot(work_dir)
    }

    fn provider_view(
        &self,
        snapshot: &QuotaSnapshot,
        provider: Implementer,
        now: i64,
        shift_percent: f64,
        lane_available: bool,
        count: usize,
        state: &ProviderAdmission,
    ) -> ProviderView {
        place::provider_view(
            place::reading_of(snapshot, provider),
            now,
            shift_percent,
            lane_available,
            count,
            state,
        )
    }

    fn place(&self, entry: &QueueEntry, licensed: &Implementers, view: &PlaceView) -> Placement {
        place::place(&PlaceInput::from_entry(entry, licensed), view)
    }

    fn fresh_admission(&self, ceilings: &Ceilings) -> AdmissionState {
        AdmissionState::with_ceilings(ceilings)
    }

    fn apply_ceilings(&self, state: &AdmissionState, ceilings: &Ceilings) -> AdmissionState {
        unit_admission::apply_ceilings(state, ceilings)
    }

    fn apply_tick(&self, state: &AdmissionState, facts: &TickFacts) -> AdmissionState {
        unit_admission::apply_tick(state, facts)
    }
}

fn submit_answer(submission: TestSubmission) -> SubmitAnswer {
    match submission {
        TestSubmission::Queued { .. } => SubmitAnswer::Queued,
        TestSubmission::Refused(refusal) => match refusal.kind {
            RefusalKind::Capacity | RefusalKind::NotLive => SubmitAnswer::Full,
            RefusalKind::Permanent => SubmitAnswer::Refused(refusal.reason),
        },
    }
}

fn review_due_files(work_dir: &Path, stage: &Stage) -> Result<Vec<String>> {
    let rounds = load_rounds(work_dir, &stage.id)?;
    let (repo, target) = stage_worktree_and_target(work_dir, stage)?;
    let current = fingerprint::compute_local(&repo, &target)
        .context("failed to compute the worktree's change fingerprint")?;
    let exempt = Exempt::for_stage(stage, work_dir, &rounds, &current);
    Ok(coverage::file_coverage(&rounds, &current, &exempt)
        .into_iter()
        .filter(|file| matches!(file.coverage, Coverage::Due(reason) if reason != DueReason::NoLongerChanged))
        .map(|file| file.path)
        .collect())
}

fn changed_source_paths(work_dir: &Path, stage: &Stage) -> Result<Vec<String>> {
    let workspace = WorkDir::new(work_dir)?;
    let repo_root = workspace
        .repo_root()
        .context("cannot resolve the repository root of the state directory")?;
    let worktree = stage_worktree_path(stage, repo_root)?;
    let repo = WorktreeGit::pinned(repo_root, &worktree)?;
    let base = changes::stage_base(&repo, work_dir)?;
    let mut paths = changes::changed_paths(&repo, &worktree, &base)?;

    let working_dir = stage.working_dir.as_deref().unwrap_or(".");
    let rooted = |path: &str| from_root(working_dir, path);
    let freeze = load_freeze(work_dir, &stage.id)?;
    let scaffold: HashSet<_> = stage
        .contracts
        .iter()
        .map(|contract| rooted(&contract.file))
        .chain(
            freeze
                .iter()
                .flat_map(|record| &record.files)
                .map(|file| rooted(&file.path)),
        )
        .collect();
    let harness: Vec<_> = stage.harness.iter().map(|glob| rooted(glob)).collect();
    paths.retain(|path| !scaffold.contains(path) && !harness_matches(path, &harness));
    Ok(paths)
}

#[cfg(test)]
#[path = "live_ports_tests.rs"]
mod tests;
