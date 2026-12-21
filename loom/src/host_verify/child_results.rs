//! Plan and record the acceptance criteria of one host gate job.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use anyhow::Result;

use super::child::{run_configured, JobTree, SUMMARY_MAX_BYTES};
use super::child_progress::{acceptance_label, Progress};
use super::results::{
    self, CheckKey, CheckPlan, CheckResult, CriterionFact, ExecutedCheck, Rerun, RunClass,
    RunFacts, StageResults, TreeRef,
};
use super::{CriterionOutcome, JobRecord, RunOrigin};
use crate::models::dispute::truncate_to_byte_limit;
use crate::models::stage::{AcceptanceCriterion, Stage};
use crate::testrun::rerun::{narrowed_command, sole_runner_invocation};
use crate::testrun::{classify, RunOutcome, RunOutput};
use crate::verify::contracts::changes::stage_base;
use crate::verify::criteria::{
    held_contract_and_execution_digests, run_acceptance_with_config, CachePolicy, CriteriaConfig,
    CriterionResult,
};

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
    let class = if job.tree.knowledge {
        RunClass::First
    } else {
        results::classify(
            results.as_ref(),
            job.stage.stage_type,
            job.record.kind,
            &tree_ref,
            job.cache != CachePolicy::Use,
        )
    };
    let plans = results::plan_checks(results.as_ref(), class, &keys);
    let mut plan = GatePlan {
        results,
        class,
        base,
        tree_ref,
        keys,
        plans,
        selected,
        facts: Vec::new(),
    };
    plan.facts = plan
        .selected
        .iter()
        .map(|&index| plan.initial_fact(index))
        .collect();
    save_facts(job, &plan);
    Ok(plan)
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
        let commands = job
            .stage
            .acceptance
            .iter()
            .map(|criterion| criterion.command().to_owned());
        progress.watch_reruns(commands.collect(), cwd.clone());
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
    if !whole.is_empty() {
        let mut config = job.config.clone().with_only(Some(whole));
        if plan.class == RunClass::Confirming {
            // A pass-cache entry can predate the final commit of the same content.
            config.cache = CachePolicy::Refresh;
        }
        run_configured(job.stage, job.tree, &config)?;
    }
    for (&index, fact) in plan.selected.iter().zip(&mut plan.facts) {
        if let CheckPlan::RunFailed(names) = &plan.plans[index] {
            fact.by_name = run_by_name(job, index, names, progress);
            if fact.by_name.is_none() {
                let config = job.config.clone().with_only(Some(BTreeSet::from([index])));
                run_configured(job.stage, job.tree, &config)?;
            }
        }
    }
    Ok(())
}

pub(super) fn run_by_name(
    job: &GateJob<'_>,
    index: usize,
    names: &[String],
    progress: &Progress,
) -> Option<u32> {
    let count = u32::try_from(names.len()).ok()?;
    let cwd = job.tree.paths.acceptance_dir.as_deref()?;
    let sole = sole_runner_invocation(job.stage.acceptance[index].command(), cwd)?;
    let narrowed = narrowed_command(&sole, cwd, names)?;
    let mut stage = job.stage.clone();
    match &mut stage.acceptance[index] {
        AcceptanceCriterion::Simple(command) => *command = narrowed,
        AcceptanceCriterion::Extended(check) => {
            check.command = narrowed;
            check.stdout_contains.clear();
        }
    }
    let mut config = job.config.clone().with_only(Some(BTreeSet::from([index])));
    config.observer = None;
    config.live_output = None;
    config.cache = CachePolicy::Bypass;
    let acceptance = run_acceptance_with_config(&stage, Some(cwd), &config).ok()?;
    let [result] = acceptance.results() else {
        return None;
    };
    let output = captured_output(result)?;
    let summary = sole.adapter.parse(&output);
    let (result, rerun) = match classify(&summary, output.exit_code) {
        // A pass stands for the whole criterion only when the narrowed run
        // executed every name it was given; a smaller count means a stop or a
        // load failure hid tests.
        RunOutcome::Passed if result.success && summary.executed >= Some(u64::from(count)) => {
            (result.clone(), Rerun::Whole)
        }
        RunOutcome::Failed => {
            let failed = sole
                .adapter
                .failed_tests(&output)
                .filter(|names| !names.is_empty())?;
            let mut result = result.clone();
            result.success = false;
            (result, results::rerun_for(failed))
        }
        _ => return None,
    };
    progress.acceptance_with_rerun(index, &result, &job.stage.setup, rerun);
    Some(count)
}

pub(super) fn rerun_of(command: &str, cwd: &Path, result: &CriterionResult) -> Rerun {
    fn failed_names(command: &str, cwd: &Path, result: &CriterionResult) -> Option<Vec<String>> {
        if result.success {
            return None;
        }
        let output = captured_output(result)?;
        let sole = sole_runner_invocation(command, cwd)?;
        if classify(&sole.adapter.parse(&output), output.exit_code) != RunOutcome::Failed {
            return None;
        }
        sole.adapter.failed_tests(&output)
    }
    failed_names(command, cwd, result).map_or(Rerun::Whole, results::rerun_for)
}

fn captured_output(result: &CriterionResult) -> Option<RunOutput<'_>> {
    (!result.timed_out && result.output_complete).then_some(RunOutput {
        stdout: &result.stdout,
        stderr: &result.stderr,
        exit_code: result.exit_code,
    })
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
    let executed: Vec<_> = outcomes
        .iter()
        .filter_map(|outcome| executed_check(plan, job, outcome, progress))
        .collect();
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
