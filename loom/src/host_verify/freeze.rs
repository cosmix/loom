//! The `Freeze` host job (common.md 4.3) and its application (4.6).
//!
//! A contract writer's freeze request queues this job for the stage base and
//! the binding of the writer's files. The child reads the contract and
//! harness files of the stage worktree once (`FreezeRun::bind`): those bytes
//! are hashed into the binding, laid over a kept checkout of the base
//! (`freeze_base`) and run there, so what is frozen is what was red; their
//! executable bits and the base's harness files the writer deleted are bound
//! and laid with them. It judges the scaffold and the module chain in that
//! checkout, runs every contract there, looking after each for a bound file
//! the run changed, runs the format gate in the worktree, and binds the
//! worktree again: a file that moved in either place voids the run. A passing
//! run leaves
//! `contract-reports.json` in its job directory. An edit of any other worktree
//! file, or a commit, changes nothing here.
//!
//! The job checks the runner's policy binding on the stage record before
//! overlaying the writer's saved choices. The run, binding and freeze all
//! use those choices (`choices::load_effective_stage`).
//!
//! Application freezes only while the binding holds; `freeze_refuse` decides
//! which failed runs go back to the waiting writer and which are filed as
//! `freeze-refusal` disputes. Interruptions, daemon stops and unreadable
//! reports or bindings carry `INFRASTRUCTURE_PREFIX`. Other cancellations
//! and already frozen stages record nothing.

use std::path::Path;

use anyhow::{bail, ensure, Context, Result};

use super::apply::Applied;
use super::freeze_base::FreezeCheckout;
use super::freeze_base_lay::{read_overlays, Overlay};
use super::freeze_refuse::{
    failure_message, refuse, refuse_failed, refuse_infrastructure, return_infrastructure,
    return_to_writer,
};
use super::freeze_run::{
    contract_site_of, from_repo_root, from_working_dir, prefix_of, run_contracts, ContractReports,
    ContractRuns, RunDirs,
};
use super::runner::DAEMON_STOPPED;
use super::{child, store, CriterionOutcome, JobRecord, JobResult, JobState};
use crate::fs::stage_store::load_stage;
use crate::models::stage::{CommandConfinement, Stage};
use crate::plan::schema::ContractSpec;
use crate::stage_service::contracts::{
    freeze_with_reports, locate, read_files, revalidate_saved, Site,
};
use crate::stage_service::Response;
use crate::verify::contracts::changes::{
    check_hidden_harness, harness_files_at, stage_base, HIDDEN_HARNESS_MARK,
};
use crate::verify::contracts::choices::{effective_contracts, load_effective_stage};
use crate::verify::contracts::collection::{freeze_scaffold, ScaffoldEdit};
use crate::verify::contracts::freeze::{
    has_base, FreezeBinding, RunRules, BUILD_FAILED, CHECKOUT_CHANGED_MARK, FILES_MOVED_MARK,
    UNVERIFIED,
};
use crate::verify::contracts::freeze_site::{bound_path_forms, check_contract_files};
use crate::verify::contracts::refusal::run_output_line;
use crate::verify::contracts::site::ContractSite;
use crate::verify::contracts::store::load_freeze;
use crate::verify::criteria::{
    plan_confinement, plan_local_binding, resolve_confinement, stage_network,
};

#[path = "freeze_format.rs"]
mod format;
pub(super) use format::format_outcome;
pub(super) use format::{gate_outcome, outcome, verdict_line};

/// The job file a passing run leaves for its application.
pub(crate) const REPORTS_FILE: &str = "contract-reports.json";
/// Prefix the waiting contract writer uses to recognize a refusal.
pub const FREEZE_REFUSED_NOTE: &str = "refused the contract run";
pub(super) const ALREADY_FROZEN: &str = "already frozen";
pub(super) const WRITER_GONE: &str = "contract writer no longer owns the stage";

pub(super) fn refused_note(detail: &str) -> String {
    format!("{FREEZE_REFUSED_NOTE}: {detail}")
}

/// The binding to `base` of the stage's contract and harness files as the
/// worktree holds them now, and the one read it hashed. Every route of a
/// request computes its digest here. `read_files` only names the files: its
/// bytes are another read, which nothing may use.
pub(super) fn capture(
    site: &Site,
    stage: &Stage,
    base: String,
) -> Result<(ContractReports, Vec<Overlay>)> {
    let (dir, harness) = (&site.working_dir, &stage.harness);
    check_hidden_harness(&site.git, dir, &base, harness, &stage.id)?;
    let prefix = prefix_of(site)?;
    let mut removed = harness_files_at(&site.git, &site.working_dir, &base, &stage.harness)?;
    let mut paths = Vec::new();
    for (path, _) in read_files(site, stage)? {
        removed.remove(&path);
        paths.push(from_repo_root(&prefix, &path));
    }
    let overlays = read_overlays(&site.worktree_root, &paths)?;
    let bound = ContractReports::unrun(&prefix, base, &overlays, removed, &stage.contracts)?;
    Ok((bound, overlays))
}

/// How the stage as it stands now differs from what `bound` names. A bound
/// file that is gone, or that loom may no longer read (a link, a directory,
/// one over the size bound), is a move too: captured again, it would only be
/// an error, which is filed instead of returned to the writer.
fn moved_since(bound: &ContractReports, work_dir: &Path, id: &str) -> Result<Option<String>> {
    let stage = load_effective_stage(id, work_dir)?;
    let site = locate(work_dir, &stage)?;
    let prefix = prefix_of(&site)?;
    let unreadable =
        |path: &&str| read_overlays(&site.worktree_root, &[from_repo_root(&prefix, path)]).is_err();
    let bound_files = bound.binding.files.keys().map(String::as_str);
    let gone: Vec<&str> = bound_files.filter(unreadable).collect();
    if !gone.is_empty() {
        return Ok(Some(format!("{FILES_MOVED_MARK} {}", gone.join(", "))));
    }
    let base = stage_base(&site.git, work_dir)?;
    let (now, _) = capture(&site, &stage, base)?;
    Ok(bound.changes(&now))
}

/// Run the freeze job `record` and write its result. A failure of the run is
/// the result's `error`; `Err` means the result itself could not be written.
pub fn run_freeze_job(work_dir: &Path, record: &JobRecord) -> Result<JobResult> {
    let mut outcomes = Vec::new();
    let checked = run(work_dir, record, &mut outcomes);
    let result = child::finish(record, outcomes, checked, None);
    store::save_result(work_dir, &record.stage_id, &result)?;
    Ok(result)
}

/// The freeze pipeline. `Ok(Some(change))` names what moved during the run.
fn run(
    work_dir: &Path,
    record: &JobRecord,
    outcomes: &mut Vec<CriterionOutcome>,
) -> Result<Option<String>> {
    let job = FreezeRun::open(work_dir, record)?;
    let edits = check_contract_files(&job.contract_site, &job.site.git, &job.base)?;
    let (mut bound, overlays) = job.bind()?;
    if let Some(mismatch) = request_mismatch(&bound.binding, record)? {
        bail!("the tree does not match the request: {mismatch}");
    }
    // Admission judged the worktree as it stood then, so the writer's choices
    // must pass on the worktree as it stands now too.
    revalidate_saved(work_dir, &record.stage_id, &job.planned, &job.site)?;
    job.prove_red(&mut bound, &overlays, &edits, outcomes)?;
    if let Some(change) = moved_since(&bound, work_dir, &record.stage_id)? {
        return Ok(Some(change));
    }
    bound.save(work_dir, record)?;
    Ok(None)
}

/// One freeze job's stage, resolved once.
pub(super) struct FreezeRun<'a> {
    work_dir: &'a Path,
    record: &'a JobRecord,
    site: Site,
    /// The same worktree with the effective stage: the writer's choices applied.
    contract_site: ContractSite,
    /// The stage's contracts before the writer's choices.
    planned: Vec<ContractSpec>,
    base: String,
    confinement: CommandConfinement,
    build_failed_is_red: bool,
}

impl<'a> FreezeRun<'a> {
    pub(super) fn open(work_dir: &'a Path, record: &'a JobRecord) -> Result<Self> {
        let mut stage = load_stage(&record.stage_id, work_dir)
            .with_context(|| format!("Failed to load stage '{}'", record.stage_id))?;
        // The runner bound the job to the stage record's policy, not the overlay.
        super::child_policy::ensure_bound_stage(&stage, work_dir)?;
        let build_failed_is_red = !has_base(work_dir, &stage)?;
        let planned = stage.contracts.clone();
        stage.contracts = effective_contracts(work_dir, &stage)?;
        let site = locate(work_dir, &stage)?;
        Ok(Self {
            work_dir,
            record,
            contract_site: contract_site_of(work_dir, &stage, &site),
            planned,
            base: stage_base(&site.git, work_dir)?,
            confinement: resolve_confinement(
                stage.sandbox.command_confinement,
                plan_confinement(work_dir),
            ),
            build_failed_is_red,
            site,
        })
    }

    /// The writer's files as the worktree holds them now, read once: their
    /// binding, and the bytes [`Self::prove_red`] runs.
    pub(super) fn bind(&self) -> Result<(ContractReports, Vec<Overlay>)> {
        capture(&self.site, &self.contract_site.stage, self.base.clone())
    }

    /// Run the contracts over the files of `bound`, whose bytes are `overlays`,
    /// in the kept checkout of the base, and add the red reports to `bound`.
    /// The checkout is restored on every path; a failed restore is the run's
    /// error only when the run had none.
    pub(super) fn prove_red(
        &self,
        bound: &mut ContractReports,
        overlays: &[Overlay],
        edits: &[ScaffoldEdit],
        outcomes: &mut Vec<CriterionOutcome>,
    ) -> Result<()> {
        // No context: `freeze_refuse` knows this error by how it starts.
        let mut checkout =
            FreezeCheckout::prepare(self.work_dir, &self.contract_site.stage, &self.base)?;
        let judged = self.judge_in(&mut checkout, bound, overlays, edits, outcomes);
        let restored = checkout.restore_base();
        match (judged, restored) {
            (Ok(()), restored) => restored,
            (Err(error), Ok(())) => Err(error),
            (Err(error), Err(restore)) => {
                let restore = format!("{restore:#}");
                tracing::warn!(job = %self.record.id, error = %restore, "cannot restore the base checkout");
                Err(error)
            }
        }
    }

    fn judge_in(
        &self,
        checkout: &mut FreezeCheckout,
        bound: &mut ContractReports,
        overlays: &[Overlay],
        edits: &[ScaffoldEdit],
        outcomes: &mut Vec<CriterionOutcome>,
    ) -> Result<()> {
        let prefix = prefix_of(&self.site)?;
        let removed = bound.binding.removed.iter();
        let removed: Vec<String> = removed.map(|path| from_repo_root(&prefix, path)).collect();
        checkout.remove(&removed)?;
        checkout.lay(overlays, edits)?;
        let dirs = RunDirs {
            root: checkout.run_root(""),
            working_dir: checkout.run_root(&prefix),
        };
        let stage = &self.contract_site.stage;
        self.check_scaffold(&dirs)?;
        let confined = self.confinement == CommandConfinement::Confined;
        let rules = RunRules {
            confinement: self.confinement,
            network: stage_network(stage, plan_local_binding(self.work_dir)),
            cache: confined.then(|| checkout.cache()),
            build_failed_is_red: self.build_failed_is_red,
        };
        let intact = || {
            let moved = checkout.moved(overlays)?;
            let moved = moved.iter().map(|path| from_working_dir(&prefix, path));
            let moved: Vec<&str> = moved.collect();
            ensure!(
                moved.is_empty(),
                "{CHECKOUT_CHANGED_MARK} {}",
                moved.join(", ")
            );
            Ok(())
        };
        let runs = ContractRuns {
            contracts: &stage.contracts,
            planned: &self.planned,
            dirs: &dirs,
            rules: &rules,
            intact: &intact,
        };
        run_contracts(self.work_dir, self.record, &runs, bound, outcomes)?;
        outcomes.push(self.static_outcome(bound)?);
        Ok(())
    }

    /// The scaffold and module chains as the checkout holds them: the base,
    /// loom's edits and the writer's files. The worktree's copy of a scaffold
    /// target is shared with the implementers and says nothing about them.
    fn check_scaffold(&self, dirs: &RunDirs) -> Result<()> {
        let contracts = &self.contract_site.stage.contracts;
        let (root, working_dir) = (&dirs.root, &dirs.working_dir);
        let check = freeze_scaffold(&self.site.git, root, working_dir, &self.base, contracts)?;
        if !check.problems.is_empty() {
            let problems = check.problems.join("; ");
            bail!("the contract session's scaffold is not accepted: {problems}");
        }
        Ok(())
    }

    /// The static gate's outcome over the bound files, run in the worktree,
    /// which holds their bytes; the build must have compiled for a
    /// compiler-backed check to be judged.
    fn static_outcome(&self, bound: &ContractReports) -> Result<CriterionOutcome> {
        let files: Vec<String> = bound.binding.files.keys().cloned().collect();
        let named = bound_path_forms(&self.contract_site, &files);
        let compiles = (bound.reports)
            .iter()
            .all(|r| r.outcome != BUILD_FAILED && r.outcome != UNVERIFIED);
        gate_outcome(&self.contract_site, self.confinement, &named, compiles)
    }
}

fn request_mismatch(binding: &FreezeBinding, record: &JobRecord) -> Result<Option<String>> {
    Ok((binding.digest()? != record.tree_digest).then(|| {
        format!(
            "the contract or harness files, or the stage base, differ from the ones the request \
             was made for; the job reads {} files at base {}",
            binding.files.len(),
            binding.base
        )
    }))
}

/// Apply a finished freeze job. Retry I/O failures, including failed
/// refusal writes, on a later tick.
pub fn apply_freeze_result(work_dir: &Path, record: &JobRecord) -> Result<Applied> {
    if load_freeze(work_dir, &record.stage_id)?.is_some() {
        return Ok(Applied::Ignored(ALREADY_FROZEN.to_string()));
    }
    match record.state {
        JobState::Passed => apply_passed(work_dir, record),
        JobState::Failed => refuse_failed(work_dir, record),
        JobState::Interrupted => {
            let failure = failure_message(work_dir, record);
            let message = format!("the contract run was interrupted\n{failure}");
            return_infrastructure(work_dir, record, &message)
        }
        // The shutdown's cancel leaves no successor job: the waiting writer
        // reads `Host job: stopped` and runs the freeze again, so the run is
        // returned to it like an interrupted one.
        JobState::Cancelled if record.detail.as_deref() == Some(DAEMON_STOPPED) => {
            let message = "the daemon stopped during the contract run; rerun the freeze";
            return_infrastructure(work_dir, record, message)
        }
        JobState::Cancelled => Ok(Applied::Ignored(format!(
            "cancelled: {}",
            record.detail.as_deref().unwrap_or("no reason recorded")
        ))),
        JobState::Queued | JobState::Running => Ok(Applied::Ignored(
            "the contract run has not finished".to_string(),
        )),
    }
}

fn apply_passed(work_dir: &Path, record: &JobRecord) -> Result<Applied> {
    let reports = match ContractReports::load(work_dir, record) {
        Ok(reports) => reports,
        Err(error) => {
            let message = format!("the contract run's reports cannot be read: {error:#}");
            return refuse_infrastructure(work_dir, record, &message);
        }
    };
    let moved = moved_since(&reports, work_dir, &record.stage_id);
    match moved {
        Ok(None) => {}
        Ok(Some(change)) => {
            let message = format!("the stage changed after its contract run: {change}");
            return refuse(work_dir, record, &message);
        }
        Err(error) => {
            // The error can name worktree files and quote git: one quoted line.
            let why = run_output_line(&format!("{error:#}"));
            if why.contains(HIDDEN_HARNESS_MARK) {
                return return_to_writer(work_dir, record, &why);
            }
            let message = format!("the stage cannot be checked against its contract run\n{why}");
            return refuse_infrastructure(work_dir, record, &message);
        }
    }
    let verified: Vec<(String, String)> = reports.binding.files.into_iter().collect();
    let response = freeze_with_reports(
        work_dir,
        &record.stage_id,
        &record.session_id,
        &reports.reports,
        &reports.run_dirs,
        &verified,
    )?;
    match response {
        Response::ContractsFrozen { files } => Ok(Applied::FreezeAccepted { files }),
        Response::Error { message } => refuse(work_dir, record, &message),
        other => refuse(
            work_dir,
            record,
            &format!("unexpected freeze answer: {other:?}"),
        ),
    }
}

#[cfg(test)]
#[path = "tests_freeze_static.rs"]
mod static_tests;
