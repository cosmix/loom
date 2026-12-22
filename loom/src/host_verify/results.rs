//! Keep the latest criterion results for subsequent jobs of the same attempt.

use std::collections::BTreeMap;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use super::store::{self, VERIFICATION_DIR};
use super::store_fs::{open_root, read_in, replace_file};
use super::{submit, JobKind, JobRecord, JobState};
use crate::fs::safe_fs;
use crate::models::stage::StageType;
use crate::validation::validate_id;
use crate::verify::contracts::completion::{contract_label, is_contract_label};

pub(crate) const RESULTS_FILE: &str = "results.json";
pub(crate) const RUN_FACTS_FILE: &str = "run-facts.json";
pub(crate) const FAILED_TEST_CAP: usize = 50;
// Match the store's record cap.
const RESULTS_MAX_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StageResults {
    pub(crate) base: String,
    pub(crate) checks: BTreeMap<String, CheckResult>,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    pub(crate) full: Option<FullRun>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TreeRef {
    pub(crate) head: String,
    pub(crate) tree_digest: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CheckResult {
    pub(crate) passed: bool,
    pub(crate) tree: TreeRef,
    pub(crate) contract: String,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    pub(crate) execution: Option<String>,
    pub(crate) rerun: Rerun,
    pub(crate) job_id: String,
}

impl CheckResult {
    /// Whether this result was recorded for `key`'s command and contract.
    pub(crate) fn matches(&self, key: &CheckKey) -> bool {
        self.contract == key.contract && self.execution == key.execution
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Rerun {
    Whole,
    Tests(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FullRun {
    pub(crate) tree: TreeRef,
    pub(crate) passed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum RunClass {
    First,
    Continued,
    Confirming,
    Forced,
    Answered,
}

impl RunClass {
    /// Whether a run of this class may report a recorded pass instead of
    /// running the check.
    pub(crate) fn may_hold(self) -> bool {
        matches!(self, Self::Continued | Self::Answered)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum CheckPlan {
    Hold(CheckResult),
    Run,
    RunFailed(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CheckKey {
    pub(crate) label: String,
    pub(crate) contract: String,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    pub(crate) execution: Option<String>,
    pub(crate) holdable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ExecutedCheck {
    pub(crate) key: CheckKey,
    pub(crate) passed: bool,
    pub(crate) rerun: Rerun,
    pub(crate) job_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RunFacts {
    pub(crate) class: RunClass,
    pub(crate) criteria: Vec<CriterionFact>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CriterionFact {
    pub(crate) label: String,
    pub(crate) held_pass: bool,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    pub(crate) by_name: Option<u32>,
    /// The rerun by name rested on an unproven parser.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) unproven: bool,
}

pub(crate) fn load(work_dir: &Path, stage_id: &str, base: &str) -> Result<Option<StageResults>> {
    let rel = results_path(stage_id)?;
    let _lock = store::lock_stage(work_dir, stage_id)?;
    read_locked(work_dir, &rel, base)
}

pub(crate) fn classify(
    results: Option<&StageResults>,
    stage_type: StageType,
    kind: JobKind,
    tree: &TreeRef,
    forced: bool,
) -> RunClass {
    if forced {
        return RunClass::Forced;
    }
    // Integration-verify completes only on a tree whose every criterion ran and
    // passed, so a completion with no record of that run confirms, however
    // little else was recorded.
    if stage_type == StageType::IntegrationVerify
        && matches!(kind, JobKind::Complete | JobKind::VerdictComplete)
        && !matches!(
            results.and_then(|results| results.full.as_ref()),
            Some(full) if full.passed && full.tree == *tree
        )
    {
        return RunClass::Confirming;
    }
    if results.is_none() {
        RunClass::First
    } else {
        RunClass::Continued
    }
}

pub(crate) fn plan_checks(
    results: Option<&StageResults>,
    class: RunClass,
    keys: &[CheckKey],
) -> Vec<CheckPlan> {
    if !class.may_hold() {
        return vec![CheckPlan::Run; keys.len()];
    }

    keys.iter()
        .map(|key| {
            let Some(prior) = results
                .and_then(|results| results.checks.get(&key.label))
                .filter(|prior| key.holdable && prior.matches(key))
            else {
                return CheckPlan::Run;
            };
            if prior.passed {
                return CheckPlan::Hold(prior.clone());
            }
            match &prior.rerun {
                Rerun::Whole => CheckPlan::Run,
                Rerun::Tests(names) => CheckPlan::RunFailed(names.clone()),
            }
        })
        .collect()
}

/// Merge what job `job_id` executed into the stage's results. Writes nothing
/// unless that job is still the stage's current, running job: a job cancelled,
/// superseded or reset since it started must not seed the next attempt.
pub(crate) fn record(
    work_dir: &Path,
    stage_id: &str,
    job_id: &str,
    base: &str,
    tree: &TreeRef,
    executed: &[ExecutedCheck],
    every_criterion: bool,
) -> Result<()> {
    let rel = results_path(stage_id)?;
    if executed.is_empty() && !every_criterion {
        return Ok(());
    }
    let _lock = store::lock_stage(work_dir, stage_id)?;
    let current = store::load_current(work_dir, stage_id)?;
    if !current.is_some_and(|job| job.id == job_id && job.state == JobState::Running) {
        tracing::info!(stage = %stage_id, job = %job_id, "not recording gate results of a job that is no longer current");
        return Ok(());
    }
    let mut results = read_locked(work_dir, &rel, base)?.unwrap_or_else(|| StageResults {
        base: base.to_owned(),
        checks: BTreeMap::new(),
        full: None,
    });
    merge_checks(&mut results, tree, executed);
    if every_criterion {
        results.full = Some(FullRun {
            tree: tree.clone(),
            passed: executed.iter().all(|check| check.passed),
        });
    }
    write_locked(work_dir, &rel, &results)
}

fn write_locked(work_dir: &Path, rel: &Path, results: &StageResults) -> Result<()> {
    let bytes =
        serde_json::to_vec_pretty(results).context("cannot encode recorded gate results")?;
    if bytes.len() > RESULTS_MAX_BYTES {
        remove_locked(work_dir, rel).context("cannot remove gate results that exceed the cap")?;
        bail!("recorded gate results exceed {RESULTS_MAX_BYTES} bytes and were removed");
    }
    replace_file(&open_root(work_dir)?, rel, &bytes)
}

fn merge_checks(results: &mut StageResults, tree: &TreeRef, executed: &[ExecutedCheck]) {
    for check in executed {
        let key = &check.key;
        if !key.holdable {
            results.checks.remove(&key.label);
            continue;
        }
        results.checks.insert(
            key.label.clone(),
            CheckResult {
                passed: check.passed,
                tree: tree.clone(),
                contract: key.contract.clone(),
                execution: key.execution.clone(),
                rerun: check.rerun.clone(),
                job_id: check.job_id.clone(),
            },
        );
    }
}

/// Drop every contract's recorded result, so that a run stopped partway leaves
/// no earlier pass.
pub(crate) fn drop_contracts(work_dir: &Path, stage_id: &str) -> Result<()> {
    let _lock = store::lock_stage(work_dir, stage_id)?;
    drop_contracts_locked(work_dir, stage_id, None)
}

/// End what stands for contract `id` (`None`: for every contract) once job
/// `failed` saw it fail: its recorded result and the full checks remembered
/// from before that job. A job cancelled since still ends them: it saw the
/// failure, and dropping a result without need only costs a run.
pub(crate) fn contract_failed(work_dir: &Path, failed: &JobRecord, id: Option<&str>) -> Result<()> {
    let _lock = store::lock_stage(work_dir, &failed.stage_id)?;
    let dropped = drop_contracts_locked(work_dir, &failed.stage_id, id);
    submit::recorded::outdate_full_checks(work_dir, failed).and(dropped)
}

fn drop_contracts_locked(work_dir: &Path, stage_id: &str, id: Option<&str>) -> Result<()> {
    let rel = results_path(stage_id)?;
    let Some(mut results) = read_any_base(work_dir, &rel)? else {
        return Ok(());
    };
    let dropped = id.map(contract_label);
    let recorded = results.checks.len();
    results.checks.retain(|label, _| match &dropped {
        Some(dropped) => label != dropped,
        None => !is_contract_label(label),
    });
    if results.checks.len() == recorded {
        return Ok(());
    }
    write_locked(work_dir, &rel, &results)
}

/// Drop everything the stage's attempt recorded: the gate results, the
/// remembered runs and the daemon's markers.
pub(crate) fn forget(work_dir: &Path, stage_id: &str) -> Result<()> {
    let rel = results_path(stage_id)?;
    let _lock = store::lock_stage(work_dir, stage_id)?;
    remove_locked(work_dir, &rel)?;
    submit::forget::forget_locked(work_dir, stage_id)
}

fn results_path(stage_id: &str) -> Result<PathBuf> {
    validate_id(stage_id).context("invalid stage id for the recorded gate results")?;
    Ok(Path::new(VERIFICATION_DIR)
        .join(stage_id)
        .join(RESULTS_FILE))
}

fn read_locked(work_dir: &Path, rel: &Path, base: &str) -> Result<Option<StageResults>> {
    Ok(read_any_base(work_dir, rel)?.filter(|results| results.base == base))
}

fn read_any_base(work_dir: &Path, rel: &Path) -> Result<Option<StageResults>> {
    let Some(bytes) = read_in(work_dir, rel, RESULTS_MAX_BYTES)
        .with_context(|| format!("cannot read {}", rel.display()))?
    else {
        return Ok(None);
    };
    match serde_json::from_slice::<StageResults>(&bytes) {
        Ok(results) => Ok(Some(results)),
        Err(error) => {
            tracing::warn!(path = %rel.display(), %error, "Ignoring malformed gate results");
            Ok(None)
        }
    }
}

fn remove_locked(work_dir: &Path, rel: &Path) -> Result<()> {
    safe_fs::safe_remove_in_workdir(open_root(work_dir)?.as_raw_fd(), rel)
        .with_context(|| format!("cannot remove {}", rel.display()))
}

pub(crate) fn rerun_for(names: Vec<String>) -> Rerun {
    if (1..=FAILED_TEST_CAP).contains(&names.len()) {
        Rerun::Tests(names)
    } else {
        Rerun::Whole
    }
}

pub(crate) fn save_run_facts(
    work_dir: &Path,
    stage_id: &str,
    job_id: &str,
    facts: &RunFacts,
) -> Result<()> {
    let bytes = serde_json::to_vec(facts).context("cannot encode gate run facts")?;
    store::save_job_file(work_dir, stage_id, job_id, RUN_FACTS_FILE, &bytes)
        .context("cannot save gate run facts")
}

pub(crate) fn load_run_facts(
    work_dir: &Path,
    stage_id: &str,
    job_id: &str,
) -> Result<Option<RunFacts>> {
    let Some(bytes) = store::load_job_file(work_dir, stage_id, job_id, RUN_FACTS_FILE)
        .context("cannot read gate run facts")?
    else {
        return Ok(None);
    };
    serde_json::from_slice(&bytes)
        .map(Some)
        .context("cannot decode gate run facts")
}

#[cfg(test)]
#[path = "results_tests.rs"]
mod tests;
