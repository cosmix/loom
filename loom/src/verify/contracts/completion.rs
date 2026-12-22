//! The contract check at stage completion (DESIGN D9).
//!
//! Every frozen file still has its frozen content, and every contract passes,
//! run from the directory `run_dir` resolves for it. Contracts
//! run through the acceptance-criteria runner with the same
//! `CommandSpec` a criterion carrying the command would get, so an identical
//! earlier pass is reused from the certified cache. The caller gates this on a
//! v2 `standard` stage with contracts.

use anyhow::{bail, Context, Result};
use std::path::Path;

use super::collection::rust::{chain_problems, run_dir_problems};
use super::drift::{drift_lines, expecting};
use super::failed_builds::FailedBuilds;
use super::run_dir::{resolve_run, ContractRun};
use super::store::{self, FreezeRecord};
use super::{normalize, resolve_adapter};
use crate::fs::safe_read::read_bounded;
use crate::models::stage::{Stage, StageType};
use crate::plan::schema::ContractSpec;
use crate::testrun::{registry, RunOutput, TestRunnerAdapter};
#[path = "completion_judge.rs"]
mod judgement;
use judgement::judge;
#[path = "failure_output.rs"]
mod failure_output;
use failure_output::failure_excerpt;
#[path = "completion_hold.rs"]
mod hold;
use hold::Holds;
pub(crate) use hold::{ContractIdentity, HoldRule, HoldingCheck};
#[path = "completion_report.rs"]
mod report;
pub(crate) use report::contract_label;
pub use report::{
    guidance, is_contract_label, output_span, without_output, ContractCheck, ContractVerdict,
    OUTPUT_LABEL,
};

use super::trial::TrialFile;
use crate::verify::criteria::{
    confined_stage_cache, plan_confinement, plan_local_binding, resolve_confinement, CachePolicy,
    CriteriaConfig, CriteriaProbe, ProbeRun, ProbeRunner,
};
use crate::verify::environment::environment_marker;

/// Fail unless every frozen file is unchanged and every contract passes.
pub fn check(
    stage: &Stage,
    work_dir: &Path,
    acceptance_dir: &Path,
    worktree_root: &Path,
    cache: Option<CachePolicy>,
) -> Result<()> {
    run(stage, work_dir, acceptance_dir, worktree_root, &[], cache)?.into_result(&stage.id)
}

/// Whether a check of every criterion (`loom check <stage>`) also runs the
/// contracts: a `standard` stage with contracts that were frozen, so the
/// gate run before completion shows what the completion check would refuse.
pub fn runs_in_full_check(stage: &Stage, work_dir: &Path) -> Result<bool> {
    Ok(stage.stage_type == StageType::Standard
        && !stage.contracts.is_empty()
        && store::load_freeze(work_dir, &stage.id)?.is_some())
}

/// What the check finds, without failing on it. `overrides` replace the
/// sha256 the freeze recorded for those frozen files: a replacement trial
/// expects its replacement bytes there, and only the trial passes any. A
/// trial's runs neither read nor store the pass cache: the bytes they ran on
/// are gone once the trial restores the frozen files.
pub fn run(
    stage: &Stage,
    work_dir: &Path,
    acceptance_dir: &Path,
    worktree_root: &Path,
    overrides: &[TrialFile],
    cache: Option<CachePolicy>,
) -> Result<ContractCheck> {
    let runner = CriteriaProbe {
        stage,
        config: probe_config(stage, work_dir, worktree_root, cache, !overrides.is_empty())?,
    };
    let place = (acceptance_dir, worktree_root);
    findings_with(stage, work_dir, place, &runner, overrides)
}

/// [`run`] without a trial's replacements, executing only the contracts for
/// which `hold` finds no recorded pass. The drift check reads every frozen
/// file whatever is held.
pub(crate) fn run_holding(
    stage: &Stage,
    work_dir: &Path,
    acceptance_dir: &Path,
    worktree_root: &Path,
    cache: Option<CachePolicy>,
    hold: HoldRule<'_>,
) -> Result<HoldingCheck> {
    let runner = CriteriaProbe {
        stage,
        config: probe_config(stage, work_dir, worktree_root, cache, false)?,
    };
    let place = (acceptance_dir, worktree_root);
    findings_holding(stage, work_dir, place, &runner, &[], hold)
}

fn probe_config(
    stage: &Stage,
    work_dir: &Path,
    worktree_root: &Path,
    cache: Option<CachePolicy>,
    trial: bool,
) -> Result<CriteriaConfig> {
    let plan = plan_confinement(work_dir);
    let confinement = resolve_confinement(stage.sandbox.command_confinement, plan);
    let mut config = CriteriaConfig::default()
        .with_plan_confinement(plan)
        .with_plan_local_binding(plan_local_binding(work_dir))
        .with_cache_dir(work_dir)
        .with_tree_root(Some(worktree_root))
        .with_stage_cache(confined_stage_cache(work_dir, &stage.id, confinement)?);
    if let Some(policy) = cache {
        config = config.with_cache_policy(policy);
    }
    if trial {
        config = config.with_cache_policy(CachePolicy::Bypass);
    }
    Ok(config)
}

/// [`run`] with `runner`; `place` is the acceptance directory and the
/// worktree root. Nothing holds: every contract runs.
fn findings_with(
    stage: &Stage,
    work_dir: &Path,
    place: (&Path, &Path),
    runner: &dyn ProbeRunner,
    overrides: &[TrialFile],
) -> Result<ContractCheck> {
    let nothing = |_: &str, _: &str, _: &ContractIdentity| None;
    Ok(findings_holding(stage, work_dir, place, runner, overrides, &nothing)?.check)
}

/// [`findings_with`], running only the contracts `hold` does not hold.
fn findings_holding(
    stage: &Stage,
    work_dir: &Path,
    (acceptance_dir, worktree_root): (&Path, &Path),
    runner: &dyn ProbeRunner,
    overrides: &[TrialFile],
    hold: HoldRule<'_>,
) -> Result<HoldingCheck> {
    let Some(record) = store::load_freeze(work_dir, &stage.id)? else {
        bail!(
            "the contracts of stage '{}' were never frozen: the contract phase did not finish",
            stage.id
        );
    };
    let mut holds = Holds::new(&record, hold)?;
    let record = expecting(record, overrides);
    let drift = drift_lines(&record, acceptance_dir, worktree_root)?;
    let place = Place {
        record: &record,
        acceptance_dir,
        worktree_root,
    };
    let mut rejected = FailedBuilds::default();
    let mut contracts = Vec::with_capacity(stage.contracts.len());
    for contract in &stage.contracts {
        // The contract as the freeze ran it: the recorded test and adapter
        // fill what the plan left open.
        let effective = store::effective_contract(&record, contract);
        let recorded = store::recorded_cwd(&record, contract);
        contracts.extend(run_contract(
            &effective,
            recorded,
            &place,
            runner,
            &mut rejected,
            &mut holds,
        )?);
    }
    Ok(holds.into_check(ContractCheck { drift, contracts }))
}

#[cfg(test)]
fn check_with(
    stage: &Stage,
    work_dir: &Path,
    acceptance_dir: &Path,
    worktree_root: &Path,
    runner: &dyn ProbeRunner,
) -> Result<()> {
    let place = (acceptance_dir, worktree_root);
    findings_with(stage, work_dir, place, runner, &[])?.into_result(&stage.id)
}

/// Where a contract runs: its stage's freeze record and directories.
struct Place<'a> {
    record: &'a FreezeRecord,
    acceptance_dir: &'a Path,
    worktree_root: &'a Path,
}

/// Resolve where and how `contract` runs: `contract` is the effective spec
/// (`store::effective_contract`: the recorded test and adapter fill what the
/// plan left open), and its run directory is its plan `cwd`, else the one
/// `recorded` for its file by the freeze, else as the freeze resolves it. Then
/// let a recorded pass stand for it (`None`: `holds` keeps the summary) or run
/// it. A contract that cannot be resolved is a failure of its own, so the
/// check still runs and reports every other contract. A Rust contract's
/// collection (its module chain and run directory) is checked whether the
/// contract is held, cached or run, since an earlier pass would otherwise hide
/// a redirect.
fn run_contract(
    contract: &ContractSpec,
    recorded: Option<&str>,
    place: &Place<'_>,
    runner: &dyn ProbeRunner,
    rejected: &mut FailedBuilds<()>,
    holds: &mut Holds<'_>,
) -> Result<Option<ContractVerdict>> {
    let adapter = resolve_adapter(contract, place.acceptance_dir);
    let resolved = match resolve_run(
        contract,
        adapter,
        place.worktree_root,
        place.acceptance_dir,
        recorded,
    ) {
        Ok(resolved) => resolved,
        Err(error) => {
            let failure = format!("contract '{}' cannot be run: {error:#}", contract.id);
            return Ok(Some(verdict(&contract.id, vec![failure], None, None)));
        }
    };
    let failures = collection_problems(contract, place, &resolved.cwd)?;
    if holds.hold(contract, &resolved, runner, failures.is_empty())? {
        return Ok(None);
    }
    execute(contract, (adapter, &resolved), failures, runner, rejected).map(Some)
}

/// Run `contract` as `resolved` and say why it does not pass, if it does not,
/// after the `failures` found without running it, with the environment marker
/// its failing output printed. A contract whose build an earlier contract of
/// `rejected` already had the compiler reject is not run: it fails naming that
/// contract, and so records nothing in the certified cache.
fn execute(
    contract: &ContractSpec,
    (adapter, resolved): (Option<&'static dyn TestRunnerAdapter>, &ContractRun),
    mut failures: Vec<String>,
    runner: &dyn ProbeRunner,
    rejected: &mut FailedBuilds<()>,
) -> Result<ContractVerdict> {
    let build = resolved.build_key();
    if let Some((first, ())) = build.as_ref().and_then(|build| rejected.get(build)) {
        failures.push(format!(
            "contract '{}' was not run: the build it shares with contract '{first}' failed",
            contract.id
        ));
        return Ok(verdict(&contract.id, failures, None, None));
    }
    let run = runner
        .run(&resolved.command, &resolved.dir)
        .with_context(|| format!("failed to run contract '{}'", contract.id))?;
    if let (Some(build), Some(adapter)) = (build, adapter) {
        if compile_rejected(adapter, &run) {
            rejected.record(build, contract.id.clone(), ());
        }
    }
    let Some(failure) = judge(contract, adapter, &resolved.command, &run) else {
        return Ok(verdict(&contract.id, failures, None, None));
    };
    failures.push(match run.bind_note() {
        Some(note) => format!("{failure}; {note}"),
        None => failure,
    });
    let output = failure_excerpt(adapter, &run);
    let marker = environment_marker(&run.stdout, &run.stderr);
    Ok(verdict(&contract.id, failures, marker, output))
}

fn verdict(
    id: &str,
    failures: Vec<String>,
    marker: Option<&'static str>,
    output: Option<String>,
) -> ContractVerdict {
    ContractVerdict {
        id: id.to_owned(),
        failures,
        marker,
        output,
    }
}

/// Whether `run` ended with the compiler rejecting the code. A cached run is a
/// certified pass, and a timed-out one has no output to read.
fn compile_rejected(adapter: &dyn TestRunnerAdapter, run: &ProbeRun) -> bool {
    !run.timed_out
        && run.output_complete
        && run.cached.is_none()
        && adapter.compile_rejected(&RunOutput {
            stdout: &run.stdout,
            stderr: &run.stderr,
            exit_code: run.exit_code,
        })
}

/// Whether `contract` runs through a Rust adapter: its `runner`, else the
/// adapter the freeze recorded (none recorded: not Rust), never one
/// re-detected from the implementer's tree. Only a contract the record does
/// not list is detected.
fn is_rust(contract: &ContractSpec, record: &FreezeRecord, acceptance_dir: &Path) -> bool {
    let entry = record
        .contracts
        .iter()
        .find(|entry| entry.id == contract.id);
    let adapter = match (contract.runner.as_deref(), entry) {
        (Some(name), _) => registry::by_name(name),
        (None, Some(entry)) => entry.adapter.as_deref().and_then(registry::by_name),
        (None, None) => resolve_adapter(contract, acceptance_dir),
    };
    adapter.is_some_and(|adapter| adapter.language() == "rust")
}

/// The chain and run-directory problems of a Rust contract, each as
/// `contract '<id>': <problem>`; `run_cwd` is its run directory relative to
/// the worktree root.
fn collection_problems(
    contract: &ContractSpec,
    place: &Place<'_>,
    run_cwd: &str,
) -> Result<Vec<String>> {
    if !is_rust(contract, place.record, place.acceptance_dir) {
        return Ok(Vec::new());
    }
    let root = place.worktree_root.canonicalize()?;
    let working = place.acceptance_dir.canonicalize()?;
    let inside = working
        .strip_prefix(&root)
        .context("the acceptance directory is outside the worktree")?;
    let source = |path: &str| {
        let bytes = read_bounded(&root, Path::new(path), store::MAX_FROZEN_FILE_BYTES).ok()?;
        String::from_utf8(bytes).ok()
    };
    let prefix = inside.to_string_lossy().replace('\\', "/");
    let file = normalize(&contract.file);
    let file = if prefix.is_empty() {
        file
    } else {
        format!("{prefix}/{file}")
    };
    // `resolve_run` has already required the test.
    let mut problems = chain_problems(&source, &file, contract.required_test()?);
    problems.extend(run_dir_problems(&source, &file, run_cwd));
    Ok(problems
        .into_iter()
        .map(|problem| format!("contract '{}': {problem}", contract.id))
        .collect())
}

#[cfg(test)]
#[path = "completion_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "completion_cache_tests.rs"]
mod cache_tests;

#[cfg(test)]
#[path = "completion_adapter_tests.rs"]
mod adapter_tests;

#[cfg(test)]
#[path = "completion_share_tests.rs"]
mod share_tests;

#[cfg(test)]
#[path = "completion_bind_refusal_tests.rs"]
mod bind_refusal_tests;

#[cfg(test)]
mod failure_output_contract_tests;

#[cfg(test)]
#[path = "completion_output_tests.rs"]
mod output_tests;
