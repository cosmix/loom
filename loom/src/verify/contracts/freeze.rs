//! Shared contract freeze preparation, validation, and judgment.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Duration;

use crate::daemon::ContractRunReport;
use crate::fs::stage_store::load_stage;
use crate::models::dispute::{strip_control, tail_to_byte_limit};
use crate::models::stage::{CommandConfinement, Stage, StageType};
use crate::plan::schema::ContractSpec;
use crate::testrun::recognize::combined_output;
use crate::testrun::{classify, RunOutcome, RunOutput, RunSummary, TestRunnerAdapter};
use crate::utils::sha256_hex;
use crate::verify::contracts::format_gate::{format_problems, static_problems};
use crate::verify::contracts::refusal::run_output_line;
use crate::verify::contracts::site::ContractSite;
use crate::verify::criteria::confined_stage_cache;
use crate::verify::environment::environment_marker;

/// How long one contract test may run.
const CONTRACT_TIMEOUT: Duration = Duration::from_secs(300);

/// The report outcome of a run whose build failed.
pub(crate) const BUILD_FAILED: &str = "build_failed";

/// Outcome of a run whose output said nothing readable but whose exit was not 0.
pub(crate) const UNVERIFIED: &str = "exit_nonzero_unverified";

/// Refusal text of a contract that does not build although the stage has a base.
pub(crate) const BUILD_AT_BASE_MARK: &str = "does not build at the stage's base";

/// Refusal text of a contract run that reached [`CONTRACT_TIMEOUT`].
pub(crate) const UNFINISHED_MARK: &str = "did not finish within";

/// Error text of a freeze whose bound worktree files moved while it ran.
pub(crate) const FILES_MOVED_MARK: &str = "the contract files changed during the freeze:";

/// Error text of a freeze whose contract run rewrote a bound file in the base checkout.
pub(crate) const CHECKOUT_CHANGED_MARK: &str =
    "a contract run changed bound files in the base checkout:";

/// Start of the error of a base checkout that could not be made or provisioned.
pub(crate) const BASE_UNAVAILABLE_MARK: &str = "the stage's base ";

/// What a freeze request and its job are bound to: the stage base and the
/// writer's files. Every path is relative to the stage's `working_dir`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FreezeBinding {
    pub base: String,
    /// The hash of every contract and harness file.
    pub files: BTreeMap<String, String>,
    /// Those of `files` their owner may execute.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub executable: BTreeSet<String>,
    /// The harness files of the base that the worktree no longer has.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub removed: BTreeSet<String>,
}

impl FreezeBinding {
    /// The sha256 of the binding's JSON form.
    pub(crate) fn digest(&self) -> Result<String> {
        Ok(sha256_hex(&serde_json::to_vec(self)?))
    }

    /// The paths whose bytes, executable bit or deletion differ in `now`.
    pub(crate) fn moved_paths<'a>(&'a self, now: &'a Self) -> Vec<&'a str> {
        let state = |binding: &'a Self, path: &str| {
            (
                binding.files.get(path),
                binding.executable.contains(path),
                binding.removed.contains(path),
            )
        };
        let paths: BTreeSet<&String> = [self, now]
            .into_iter()
            .flat_map(|binding| binding.files.keys().chain(&binding.removed))
            .collect();
        paths
            .into_iter()
            .filter(|path| state(self, path) != state(now, path))
            .map(String::as_str)
            .collect()
    }
}

/// Whether some dependency of `stage` is a standard stage.
pub(crate) fn has_base(work_dir: &Path, stage: &Stage) -> Result<bool> {
    for id in &stage.dependencies {
        let dependency =
            load_stage(id, work_dir).with_context(|| format!("cannot load dependency `{id}`"))?;
        if dependency.stage_type == StageType::Standard {
            return Ok(true);
        }
    }
    Ok(false)
}

/// A red is a failing test, an unparsed non-zero exit, or a compile rejection
/// in a stage without a standard dependency. A stopped build or a run without
/// an exit code is refused. Environment markers also refuse test failures and
/// unparsed runs.
///
/// The bun_test, jest, vitest, mocha, node_test, pest, unittest, phpunit and
/// minitest adapters never set `build_failed`. A missing import in those runners
/// reads as `failed` or `exit_nonzero_unverified`, both red with or without a base.
pub(crate) fn judge_run(
    contract: &ContractSpec,
    adapter: Option<&dyn TestRunnerAdapter>,
    summary: RunSummary,
    exit: Option<i32>,
    streams: Option<(&str, &str)>,
    compile_rejected: bool,
    build_failed_is_red: bool,
) -> Result<ContractRunReport, String> {
    let id = &contract.id;
    let outcome = match adapter.map(|_| classify(&summary, exit)) {
        Some(RunOutcome::Failed) => "failed",
        Some(RunOutcome::BuildFailed) if compile_rejected && !build_failed_is_red => {
            return Err(build_at_base_refusal(id, streams))
        }
        Some(RunOutcome::BuildFailed) if compile_rejected => BUILD_FAILED,
        Some(RunOutcome::BuildFailed) => return Err(stopped_build_refusal(id, streams)),
        Some(RunOutcome::Passed) => {
            return Err(format!(
                "contract `{id}` passes before implementation, so it cannot tell right from \
             wrong: make {} assert behaviour the stage has not built yet",
                contract.file
            ))
        }
        Some(RunOutcome::NotSelected) => return Err(not_selected_refusal(contract)),
        Some(RunOutcome::Unparsed) | None if exit != Some(0) => UNVERIFIED,
        Some(RunOutcome::Unparsed) | None => {
            return Err(format!(
                "contract `{id}` exited 0 and its output showed no failing test, so nothing \
                 shows it fails"
            ))
        }
    };
    if exit.is_none() {
        return Err(signal_stopped_refusal(id));
    }
    if outcome != BUILD_FAILED {
        refuse_environment_red(id, streams)?;
    }
    Ok(ContractRunReport {
        contract_id: id.clone(),
        adapter: adapter.map(|adapter| adapter.name().to_string()),
        outcome: outcome.to_string(),
        exit_code: exit,
    })
}

fn not_selected_refusal(contract: &ContractSpec) -> String {
    format!(
        "contract `{}`: the runner did not select the test `{}` in {}; its name \
         must be exactly the one the runner filters by",
        contract.id,
        contract.test.as_deref().unwrap_or(""),
        contract.file
    )
}

/// The refusal shared by the runner and the daemon's report check.
pub(crate) fn build_at_base_message(id: &str) -> String {
    format!(
        "contract `{id}` {BUILD_AT_BASE_MARK}, and this stage has a base: \
         a contract must build against the merged skeleton and fail"
    )
}

/// The most of a rejected build's output its refusal quotes, from its end.
const BUILD_OUTPUT_TAIL_BYTES: usize = 4000;

fn build_at_base_refusal(id: &str, streams: Option<(&str, &str)>) -> String {
    let output = streams.map_or_else(
        || "(no output)".to_string(),
        |(stdout, stderr)| {
            let combined = combined_output(&RunOutput {
                stdout,
                stderr,
                exit_code: None,
            });
            let mut lines: Vec<_> = combined.lines().rev().take(40).collect();
            lines.reverse();
            // Stripped before the cut: escaped, a control character takes six bytes.
            let output = strip_control(&lines.join("\n"), &['\n', '\t']);
            run_output_line(&tail_to_byte_limit(&output, BUILD_OUTPUT_TAIL_BYTES))
        },
    );
    format!(
        "{}. Build output (last 40 lines, control characters stripped):\n{output}",
        build_at_base_message(id)
    )
}

/// The refusal for a run a signal ended before it produced an exit code.
fn signal_stopped_refusal(id: &str) -> String {
    format!(
        "contract `{id}` ended without an exit code (a signal stopped it), so its red \
         proves nothing about the implementation: run the freeze again"
    )
}

/// The most of a stopped build's output its refusal quotes, from its end.
const STOPPED_BUILD_TAIL_BYTES: usize = 2048;

/// The refusal for a build the toolchain or the boundary stopped before the
/// compiler judged the code, quoting the end of its output.
fn stopped_build_refusal(id: &str, streams: Option<(&str, &str)>) -> String {
    let quoted = streams.map_or_else(
        || "(no output)".to_string(),
        |(stdout, stderr)| {
            let output = RunOutput {
                stdout,
                stderr,
                exit_code: None,
            };
            let tail = tail_to_byte_limit(&combined_output(&output), STOPPED_BUILD_TAIL_BYTES);
            run_output_line(&tail)
        },
    );
    format!(
        "contract `{id}`: the build stopped before the compiler judged the code (a toolchain \
         or boundary failure), so its red proves nothing about the implementation; its output \
         ends:\n{quoted}"
    )
}

/// Refuse a red whose `(stdout, stderr)` carries an environment marker. The
/// check applies even when the runner's summary parsed: a contract whose
/// expected failure message itself contains such a marker cannot be frozen.
/// Accepted, since a parsed summary can still come from a test that failed
/// for the environment's reason.
fn refuse_environment_red(id: &str, streams: Option<(&str, &str)>) -> Result<(), String> {
    match streams.and_then(|(out, err)| environment_marker(out, err)) {
        Some(marker) => Err(format!(
            "contract '{id}' fails for an environment reason ({marker}), so its red proves \
             nothing about the implementation: the test must run inside loom's confinement \
             (no network, no nested OS sandbox, writes only in the tree and TMPDIR)"
        )),
        None => Ok(()),
    }
}

/// The static gate: a frozen file cannot change, so a contract or harness file
/// that fails one of the stage's formatter checks, or that a lint or search
/// check names (`static_problems`), is refused before the freeze.
/// `contracts_compile` lets the compiler-backed lints run.
pub(crate) fn check_formatting(
    site: &ContractSite,
    confinement: CommandConfinement,
    written: &[String],
    contracts_compile: bool,
) -> Result<()> {
    let stage = &site.stage;
    let cache = confined_stage_cache(&site.work_dir, &stage.id, confinement)?;
    let mut problems = format_problems(
        &stage.acceptance,
        &stage.setup,
        &site.worktree_root,
        &site.working_dir,
        confinement,
        cache.as_ref(),
        written,
    )?;
    problems.extend(static_problems(
        stage,
        &site.worktree_root,
        &site.working_dir,
        confinement,
        written,
        contracts_compile,
        cache.as_ref(),
    )?);
    refuse(
        &stage.id,
        problems,
        "Every contract file and harness file must pass the stage's formatter checks, and no lint or search check of the stage may name a file you wrote: run the repository's formatter over them (for Rust, `cargo fmt --all`), fix what the checks name, then",
    )
}

/// A freeze refused for the problems it lists, with the way out.
#[derive(Debug)]
struct Refusal {
    problems: Vec<String>,
    message: String,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for Refusal {}

/// What a failed attempt tells the operator: the problems a refusal listed,
/// else the error the attempt failed with.
pub(crate) fn listed_problems(error: &anyhow::Error) -> Vec<String> {
    refused_problems(error).map_or_else(|| vec![format!("{error:#}")], <[String]>::to_vec)
}

/// The problems `error` lists when it is a refusal of this module; `None`
/// for any other error, such as a check that could not run.
pub(crate) fn refused_problems(error: &anyhow::Error) -> Option<&[String]> {
    error
        .downcast_ref::<Refusal>()
        .map(|refused| refused.problems.as_slice())
}

/// Fail with every problem listed, and the way out.
pub(crate) fn refuse(stage_id: &str, problems: Vec<String>, fix: &str) -> Result<()> {
    if problems.is_empty() {
        return Ok(());
    }
    let list: Vec<String> = problems
        .iter()
        .map(|problem| format!("  - {problem}"))
        .collect();
    let message = format!(
        "Contracts not frozen:\n{}\n{fix} run `loom stage contracts freeze {stage_id}` again.",
        list.join("\n")
    );
    Err(Refusal { problems, message }.into())
}

mod prepared;
#[cfg(test)]
pub(crate) use prepared::judge_prepared_result;
#[cfg(test)]
pub(crate) use prepared::judge_prepared_result_at;
pub(crate) use prepared::{prepare_contract, run_prepared, JudgedRun, PreparedContract, RunRules};

#[cfg(test)]
#[path = "freeze_environment_tests.rs"]
mod environment_tests;
