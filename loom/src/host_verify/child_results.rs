//! Plan and record the acceptance criteria of one host gate job.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use anyhow::Result;

use super::child::{run_configured, JobTree, SUMMARY_MAX_BYTES};
use super::child_contracts::ContractHold;
use super::child_progress::{acceptance_label, Progress};
use super::results::{
    self, CheckKey, CheckPlan, CheckResult, CriterionFact, ExecutedCheck, Rerun, RunClass,
    RunFacts, StageResults, TreeRef,
};
use super::{CriterionOutcome, JobKind, JobRecord, RunOrigin};
use crate::models::dispute::truncate_to_byte_limit;
use crate::models::stage::{Stage, StageType};
use crate::testrun::{TestRunnerAdapter, UNPROVEN_RERUN_MARK};
use crate::verify::contracts::changes::stage_base;
use crate::verify::criteria::{
    held_contract_and_execution_digests, CachePolicy, CriteriaConfig, CriterionResult,
};

#[path = "child_results_parallel.rs"]
mod parallel;
#[path = "child_rerun.rs"]
mod rerun;
#[cfg(test)]
pub(super) use rerun::rerun_of;
pub(super) use rerun::{rerun_of_criterion, run_by_name, ByName};

pub(super) struct GateJob<'a> {
    pub(super) work_dir: &'a Path,
    pub(super) stage: &'a Stage,
    pub(super) tree: &'a JobTree,
    pub(super) record: &'a JobRecord,
    pub(super) config: &'a CriteriaConfig,
    pub(super) cache: CachePolicy,
}

pub(super) struct GatePlan {
    pub(super) results: Option<StageResults>,
    pub(super) class: RunClass,
    pub(super) base: Option<String>,
    pub(super) tree_ref: TreeRef,
    pub(super) keys: Vec<CheckKey>,
    pub(super) plans: Vec<CheckPlan>,
    selected: Vec<usize>,
    facts: Vec<CriterionFact>,
    job_id: String,
    contracts: Vec<ExecutedCheck>,
}

pub(super) fn open(job: &GateJob<'_>) -> Result<GatePlan> {
    let selected = selected_indices(job)?;
    let keys = check_keys(job);
    let tree_ref = TreeRef {
        head: job.record.head.clone(),
        tree_digest: job.record.tree_digest.clone(),
    };
    let base = record_base(job);
    let results = match &base {
        Some(base) => results::load(job.work_dir, &job.stage.id, base)?,
        None => None,
    };
    let (class, plans) = plan_job(job, results.as_ref(), &tree_ref, &keys);
    let mut plan = GatePlan {
        results,
        class,
        base,
        tree_ref,
        keys,
        plans,
        selected,
        facts: Vec::new(),
        job_id: job.record.id.clone(),
        contracts: Vec::new(),
    };
    plan.facts = plan
        .selected
        .iter()
        .map(|&index| plan.initial_fact(index))
        .collect();
    save_facts(job, &plan);
    Ok(plan)
}

/// The job's class and what it does with each criterion.
fn plan_job(
    job: &GateJob<'_>,
    results: Option<&StageResults>,
    tree: &TreeRef,
    keys: &[CheckKey],
) -> (RunClass, Vec<CheckPlan>) {
    let class = if job.tree.knowledge {
        RunClass::First
    } else {
        results::classify(
            results,
            job.stage.stage_type,
            job.record.kind,
            tree,
            job.cache != CachePolicy::Use,
        )
    };
    let plans = results::plan_checks(results, class, keys);
    // A full run stays on record after a later check failed or passed on
    // another tree, so it alone does not show every criterion ran on this one.
    let confirms = matches!(
        job.record.kind,
        JobKind::Complete | JobKind::VerdictComplete
    );
    if class == RunClass::Continued
        && job.stage.stage_type == StageType::IntegrationVerify
        && confirms
        && !held_on(keys, &plans, tree)
    {
        let class = RunClass::Confirming;
        return (class, results::plan_checks(results, class, keys));
    }
    (class, plans)
}

/// Whether every holdable criterion is held from a run on `tree`.
fn held_on(keys: &[CheckKey], plans: &[CheckPlan], tree: &TreeRef) -> bool {
    keys.iter().zip(plans).all(|(key, plan)| {
        !key.holdable || matches!(plan, CheckPlan::Hold(result) if result.tree == *tree)
    })
}

fn selected_indices(job: &GateJob<'_>) -> Result<Vec<usize>> {
    let only = job
        .record
        .criteria
        .as_ref()
        .map(|indices| indices.iter().copied().collect());
    let config = job.config.clone().with_only(only);
    config.check_selection(job.stage)?;
    Ok((0..job.stage.acceptance.len())
        .filter(|&index| config.selects(index))
        .collect())
}

fn check_keys(job: &GateJob<'_>) -> Vec<CheckKey> {
    held_contract_and_execution_digests(
        job.stage,
        job.tree.paths.acceptance_dir.as_deref(),
        job.config,
    )
    .into_iter()
    .enumerate()
    .map(|(index, (contract, execution))| CheckKey {
        label: acceptance_label(index),
        holdable: contract.is_some() && job.config.memory_journals.is_none(),
        contract: contract.unwrap_or_default(),
        execution,
    })
    .collect()
}

fn record_base(job: &GateJob<'_>) -> Option<String> {
    if job.tree.knowledge {
        return None;
    }
    match stage_base(&job.tree.git, job.work_dir) {
        Ok(base) => Some(base),
        Err(error) => {
            tracing::warn!(stage = %job.stage.id, %error, "cannot resolve the base for gate results");
            None
        }
    }
}

impl GatePlan {
    pub(super) fn contract_hold(&self) -> Option<ContractHold<'_>> {
        self.base.as_ref()?;
        Some(ContractHold {
            results: self.results.as_ref(),
            class: self.class,
            job_id: &self.job_id,
        })
    }

    pub(super) fn note_contracts(&mut self, executed: Vec<ExecutedCheck>) {
        self.contracts.extend(executed);
    }

    fn initial_fact(&self, index: usize) -> CriterionFact {
        let key = &self.keys[index];
        let held_pass = matches!(self.plans[index], CheckPlan::Run)
            && matches!(self.class, RunClass::Forced | RunClass::Confirming)
            && self
                .results
                .as_ref()
                .and_then(|record| record.checks.get(&key.label))
                .is_some_and(|check| check.passed && check.matches(key));
        CriterionFact {
            label: key.label.clone(),
            held_pass,
            by_name: None,
            unproven: false,
        }
    }
}

fn save_facts(job: &GateJob<'_>, plan: &GatePlan) {
    let facts = RunFacts {
        class: plan.class,
        criteria: plan.facts.clone(),
    };
    if let Err(error) = results::save_run_facts(job.work_dir, &job.stage.id, &job.record.id, &facts)
    {
        tracing::warn!(stage = %job.stage.id, job = %job.record.id, %error, "cannot save gate run facts");
    }
}

pub(super) fn run(plan: &mut GatePlan, job: &GateJob<'_>, progress: &Arc<Progress>) -> Result<()> {
    if let Some(cwd) = &job.tree.paths.acceptance_dir {
        progress.watch_reruns(job.stage.acceptance.clone(), cwd.clone());
    }
    let result = run_plans(plan, job, progress);
    save_facts(job, plan);
    result
}

fn run_plans(plan: &mut GatePlan, job: &GateJob<'_>, progress: &Progress) -> Result<()> {
    let mut whole = BTreeSet::new();
    for &index in &plan.selected {
        match &plan.plans[index] {
            CheckPlan::Hold(result) => {
                let command = job.stage.acceptance[index].command();
                progress.record(held_outcome(index, command, result), None);
            }
            CheckPlan::Run => {
                whole.insert(index);
            }
            CheckPlan::RunFailed(_) => {}
        }
    }
    if job.stage.stage_type == StageType::Standard {
        return parallel::run(plan, job, progress, whole);
    }
    let class = plan.class;
    run_whole(class, job, whole)?;
    for (&index, fact) in plan.selected.iter().zip(&mut plan.facts) {
        if let CheckPlan::RunFailed(names) = &plan.plans[index] {
            if let Some(by_name) = run_by_name(job, index, names) {
                apply_by_name(job, progress, index, fact, by_name);
            } else {
                run_whole(class, job, BTreeSet::from([index]))?;
            }
        }
    }
    Ok(())
}

fn run_whole(class: RunClass, job: &GateJob<'_>, indices: BTreeSet<usize>) -> Result<()> {
    if indices.is_empty() {
        return Ok(());
    }
    let mut config = job.config.clone().with_only(Some(indices));
    if class == RunClass::Confirming {
        // A pass-cache entry can predate the final commit of the same content.
        config.cache = CachePolicy::Refresh;
    }
    run_configured(job.stage, job.tree, &config)
}

fn apply_by_name(
    job: &GateJob<'_>,
    progress: &Progress,
    index: usize,
    fact: &mut CriterionFact,
    by_name: ByName,
) {
    fact.by_name = Some(by_name.count);
    fact.unproven = by_name.note.is_some();
    record_by_name(
        progress,
        index,
        &by_name.result,
        &job.stage.setup,
        by_name.rerun,
        by_name.note.as_deref(),
    );
}

/// The note carried on a narrowed rerun whose parser is unproven; `None` for
/// a proven adapter.
pub(super) fn rerun_note(adapter: &dyn TestRunnerAdapter) -> Option<String> {
    (!adapter.failed_tests_proven()).then(|| {
        format!(
            "{UNPROVEN_RERUN_MARK}: {} names failed tests from its documented output only, \
             so these may not be the tests that failed; loom check <stage-id> --rerun runs \
             the whole command",
            adapter.name()
        )
    })
}

/// Record a narrowed rerun, passing its rerun names and any unproven-parser
/// note through to `progress`.
pub(super) fn record_by_name(
    progress: &Progress,
    index: usize,
    result: &CriterionResult,
    setup: &[String],
    rerun: Rerun,
    note: Option<&str>,
) {
    match note {
        None => progress.acceptance_with_rerun(index, result, setup, rerun),
        Some(note) => progress.acceptance_noted(index, result, setup, rerun, note),
    }
}

pub(super) fn held_outcome(index: usize, command: &str, result: &CheckResult) -> CriterionOutcome {
    let head: String = result.tree.head.chars().take(9).collect();
    let summary = format!(
        "  ✓ held: passed on {head} in job {}: {command}",
        result.job_id
    );
    CriterionOutcome {
        label: acceptance_label(index),
        passed: true,
        summary: truncate_to_byte_limit(&summary, SUMMARY_MAX_BYTES),
        log: None,
        duration_ms: None,
        origin: Some(RunOrigin::Kept),
    }
}

pub(super) fn store(
    plan: &GatePlan,
    job: &GateJob<'_>,
    outcomes: &[CriterionOutcome],
    progress: &Progress,
) {
    let Some(base) = &plan.base else {
        return;
    };
    let mut executed: Vec<_> = outcomes
        .iter()
        .filter_map(|outcome| executed_check(plan, job, outcome, progress))
        .collect();
    executed.extend(plan.contracts.iter().cloned());
    // A held result, a pass-cache hit or a rerun by name did not execute its
    // whole check, so the job did not run every criterion of the selection.
    let every_criterion = job.record.criteria.is_none()
        && outcomes
            .iter()
            .all(|outcome| !matches!(outcome.origin, Some(RunOrigin::Kept | RunOrigin::Cached)))
        && plan.facts.iter().all(|fact| fact.by_name.is_none());
    if let Err(error) = results::record(
        job.work_dir,
        &job.stage.id,
        &job.record.id,
        base,
        &plan.tree_ref,
        &executed,
        every_criterion,
    ) {
        tracing::warn!(stage = %job.stage.id, job = %job.record.id, %error, "cannot store gate results");
    }
}

/// The record of an acceptance outcome the job executed or took from the pass
/// cache; `None` for a held outcome or any other label.
fn executed_check(
    plan: &GatePlan,
    job: &GateJob<'_>,
    outcome: &CriterionOutcome,
    progress: &Progress,
) -> Option<ExecutedCheck> {
    if !matches!(outcome.origin, Some(RunOrigin::Ran | RunOrigin::Cached)) {
        return None;
    }
    let index = outcome
        .label
        .strip_prefix("acceptance-")?
        .parse::<usize>()
        .ok()?;
    Some(ExecutedCheck {
        key: plan.keys.get(index)?.clone(),
        passed: outcome.passed,
        rerun: if outcome.passed {
            Rerun::Whole
        } else {
            progress.rerun(index)
        },
        job_id: job.record.id.clone(),
    })
}
