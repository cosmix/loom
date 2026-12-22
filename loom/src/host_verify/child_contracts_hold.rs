//! Contracts a continued check reports from the stage's recorded results
//! instead of running them, under the rule the acceptance criteria follow
//! (`results::plan_checks`), and what each run leaves of those results.

use std::path::Path;

use anyhow::Result;

use super::super::child::{JobTree, Progress};
use super::super::results::{
    self, CheckKey, CheckPlan, CheckResult, ExecutedCheck, Rerun, RunClass, StageResults, TreeRef,
};
use super::super::{CriterionOutcome, JobRecord, RunOrigin};
use super::{outcome, record_drift, record_verdict};
use crate::models::stage::Stage;
use crate::verify::contracts::changes::stage_base;
use crate::verify::contracts::completion::{
    contract_label, is_contract_label, ContractCheck, ContractIdentity, HoldingCheck,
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

/// Drop the recorded results a contracts check contradicts: of the contracts
/// that failed, or of every contract when a frozen file has drifted.
pub(super) fn drop_failed(
    work_dir: &Path,
    stage: &Stage,
    tree: &JobTree,
    record: &JobRecord,
    check: &ContractCheck,
) {
    if !check.drift.is_empty() {
        return drop_contract_results(work_dir, stage, tree, record, None);
    }
    let failed: Vec<String> = check
        .contracts
        .iter()
        .filter(|contract| !contract.failures.is_empty())
        .map(|contract| contract.id.clone())
        .collect();
    if !failed.is_empty() {
        drop_contract_results(work_dir, stage, tree, record, Some(&failed));
    }
}

/// Drop the recorded results of the contracts `failed` (`None`: of every
/// contract), so that no later check holds what this job saw fail. A stage
/// without a record gets none. An error is logged and never the job's.
pub(in crate::host_verify) fn drop_contract_results(
    work_dir: &Path,
    stage: &Stage,
    tree: &JobTree,
    record: &JobRecord,
    failed: Option<&[String]>,
) {
    if let Err(error) = drop_recorded(work_dir, stage, tree, record, failed) {
        tracing::warn!(stage = %stage.id, job = %record.id, error = %format!("{error:#}"),
            "cannot drop the recorded results of failed contracts");
    }
}

fn drop_recorded(
    work_dir: &Path,
    stage: &Stage,
    tree: &JobTree,
    record: &JobRecord,
    failed: Option<&[String]>,
) -> Result<()> {
    let base = stage_base(&tree.git, work_dir)?;
    let Some(results) = results::load(work_dir, &stage.id, &base)? else {
        return Ok(());
    };
    let failed: Option<Vec<String>> =
        failed.map(|ids| ids.iter().map(|id| contract_label(id)).collect());
    let dropped: Vec<ExecutedCheck> = results
        .checks
        .into_keys()
        .filter(|label| match &failed {
            Some(labels) => labels.contains(label),
            None => is_contract_label(label),
        })
        .map(|label| not_holdable(label, &record.id))
        .collect();
    if dropped.is_empty() {
        return Ok(());
    }
    let tree_ref = TreeRef {
        head: record.head.clone(),
        tree_digest: record.tree_digest.clone(),
    };
    results::record(
        work_dir, &stage.id, &record.id, &base, &tree_ref, &dropped, false,
    )
}

/// The entry that makes `results::record` remove the result under `label`.
fn not_holdable(label: String, job_id: &str) -> ExecutedCheck {
    ExecutedCheck {
        key: CheckKey {
            label,
            contract: String::new(),
            execution: None,
            holdable: false,
        },
        passed: false,
        rerun: Rerun::Whole,
        job_id: job_id.to_string(),
    }
}
