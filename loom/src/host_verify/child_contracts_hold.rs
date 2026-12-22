//! Contracts a continued check reports from the stage's recorded results
//! instead of running them, under the rule the acceptance criteria follow
//! (`results::plan_checks`), and what each run leaves of those results.

use std::path::Path;

use super::super::child::Progress;
use super::super::results::{
    self, CheckKey, CheckPlan, CheckResult, ExecutedCheck, Rerun, RunClass, StageResults,
};
use super::super::{CriterionOutcome, JobRecord, RunOrigin};
use super::{outcome, record_drift, record_verdict};
use crate::models::stage::Stage;
use crate::verify::contracts::completion::{
    contract_label, observing_failures, ContractFailure, ContractIdentity, HoldingCheck,
};

/// What decides which contracts of a check hold: the results the stage's
/// record had when the job opened it, and the job's class and id.
pub(in crate::host_verify) struct ContractHold<'a> {
    pub(in crate::host_verify) results: Option<&'a StageResults>,
    pub(in crate::host_verify) class: RunClass,
    pub(in crate::host_verify) job_id: &'a str,
}

impl ContractHold<'_> {
    /// The rule `completion::run_holding` asks for each contract.
    pub(super) fn rule(&self) -> impl Fn(&str, &str, &ContractIdentity) -> Option<String> + '_ {
        |id, command, identity| {
            let key = contract_key(id, Some(identity));
            match results::plan_checks(self.results, self.class, &[key]).pop() {
                Some(CheckPlan::Hold(recorded)) => Some(held_summary(&recorded, command)),
                _ => None,
            }
        }
    }
}

/// The key contract `id` is recorded under; without a definition nothing may
/// hold it.
fn contract_key(id: &str, identity: Option<&ContractIdentity>) -> CheckKey {
    let definition = identity.and_then(|identity| identity.definition.clone());
    CheckKey {
        label: contract_label(id),
        holdable: definition.is_some(),
        contract: definition.unwrap_or_default(),
        execution: identity.and_then(|identity| identity.execution.clone()),
    }
}

/// The summary of a held contract, in the shape `child_results::held_outcome`
/// gives a held criterion.
fn held_summary(recorded: &CheckResult, command: &str) -> String {
    let head: String = recorded.tree.head.chars().take(9).collect();
    format!(
        "  ✓ held: passed on {head} in job {}: {command}",
        recorded.job_id
    )
}

/// Record the outcomes of `holding` as `record_check` does, held contracts
/// included, in the order the stage lists its contracts.
pub(super) fn record_holding(progress: &Progress, stage: &Stage, holding: &HoldingCheck) {
    record_drift(progress, &holding.check);
    for contract in &stage.contracts {
        if let Some(summary) = holding.held.get(&contract.id) {
            let held = CriterionOutcome {
                origin: Some(RunOrigin::Kept),
                ..outcome(&contract_label(&contract.id), true, summary)
            };
            progress.record(held, None);
            continue;
        }
        let mut verdicts = holding.check.contracts.iter();
        if let Some(verdict) = verdicts.find(|verdict| verdict.id == contract.id) {
            record_verdict(progress, verdict);
        }
    }
}

/// What job `job_id` has to record: one check per contract with a verdict. A
/// held contract is absent, so its result keeps the tree it passed on. While a
/// frozen file has drifted no verdict may stand later: the definition digest
/// names the frozen content, which is not what ran.
pub(super) fn executed_checks(holding: &HoldingCheck, job_id: &str) -> Vec<ExecutedCheck> {
    let drifted = !holding.check.drift.is_empty();
    let verdicts = holding.check.contracts.iter();
    verdicts
        .map(|verdict| {
            let mut key = contract_key(&verdict.id, holding.identities.get(&verdict.id));
            key.holdable &= !drifted;
            ExecutedCheck {
                key,
                passed: verdict.failures.is_empty(),
                rerun: Rerun::Whole,
                job_id: job_id.to_string(),
            }
        })
        .collect()
}

/// Run `check`, the contracts of job `record`, ending what stands for each
/// contract as soon as it fails, or for every contract once a frozen file has
/// drifted: the job can be stopped before its next contract ends, or leave its
/// results unstored (a changed tree), and no later check may report a pass
/// for what this one saw fail.
pub(super) fn ending_failed<T>(
    work_dir: &Path,
    record: &JobRecord,
    check: impl FnOnce() -> T,
) -> T {
    ending(work_dir, record, check, |failure| match failure {
        ContractFailure::Drift => None,
        ContractFailure::Contract(id) => Some(id),
    })
}

/// [`ending_failed`] for a completion, whose one outcome of every contract
/// names none that failed: the first failure ends the hold of every contract.
pub(in crate::host_verify) fn ending_every<T>(
    work_dir: &Path,
    record: &JobRecord,
    check: impl FnOnce() -> T,
) -> T {
    ending(work_dir, record, check, |_| None)
}

fn ending<T>(
    work_dir: &Path,
    record: &JobRecord,
    check: impl FnOnce() -> T,
    ended: fn(&ContractFailure) -> Option<&str>,
) -> T {
    let (work_dir, record) = (work_dir.to_path_buf(), record.clone());
    let observer =
        move |failure: &ContractFailure| drop_contract_results(&work_dir, &record, ended(failure));
    observing_failures(observer, check)
}

/// End what stands for contract `id` (`None`: for every contract). An error is
/// logged and never the job's.
pub(in crate::host_verify) fn drop_contract_results(
    work_dir: &Path,
    record: &JobRecord,
    id: Option<&str>,
) {
    if let Err(error) = results::contract_failed(work_dir, record, id) {
        tracing::warn!(stage = %record.stage_id, job = %record.id, error = %format!("{error:#}"),
            "cannot drop what stands for a failed contract");
    }
}

/// Drop every contract's recorded result ahead of a run that may hold none.
pub(super) fn drop_every(work_dir: &Path, record: &JobRecord) {
    if let Err(error) = results::drop_contracts(work_dir, &record.stage_id) {
        tracing::warn!(stage = %record.stage_id, job = %record.id, error = %format!("{error:#}"),
            "cannot drop the recorded results of the contracts");
    }
}
