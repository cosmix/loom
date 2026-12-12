//! Verification-only checks used by the stage completion command: by the
//! operator's `loom stage complete` on the host, and by the daemon's
//! completion job (`host_verify::child_complete`).

use crate::models::stage::{Stage, StageType, TruthCheck};
use crate::plan::parser::{parse_plan, ParsedPlan};
use crate::plan::schema::CommandConfinement;
use crate::verify::criteria::{
    confined_stage_cache, plan_confinement, resolve_confinement, CachePolicy,
};
use crate::verify::duplicate_detection::detect_duplicate_symbols;
use crate::verify::goal_backward::plan::{self, LoadedGoal};
use crate::verify::goal_backward::VerificationGap;
use crate::verify::wiring_detection::{detect_unwired_files, UnwiredFile};
use anyhow::{bail, Context, Result};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

mod aggregated;
pub(crate) use aggregated::completed_definitions;
pub(crate) mod complete_verification_v2;
mod failure;
pub(crate) use failure::CompletionFailure;
pub(crate) mod guidance;
pub(crate) mod knowledge;
pub(crate) mod knowledge_baseline;
mod knowledge_scope;
pub(crate) mod resolved;
pub(crate) mod static_gates;

#[cfg(test)]
mod cache_policy_tests;
#[cfg(test)]
mod failure_contract_tests;
#[cfg(test)]
mod vouch_slot_tests;

#[cfg(test)]
mod knowledge_contract_tests;

pub(crate) struct VerificationChecks<'a> {
    pub stage: &'a Stage,
    pub stage_id: &'a str,
    pub acceptance_dir: Option<&'a Path>,
    pub worktree_root: Option<&'a Path>,
    /// Leave test integrity and the review gate to the daemon, which checks
    /// them when it applies a completion job's result.
    pub daemon_gates: bool,
    /// Fail the completion when unwired-file or duplicate-symbol detection
    /// cannot run, instead of warning.
    pub fail_closed: bool,
    /// Policy from `--no-cache` for contract and impact tests. `None` uses the environment.
    pub cache: Option<CachePolicy>,
    /// Expected policy of a daemon-owned job; operator checks have none.
    pub expected_policy: Option<&'a str>,
    pub emit: fn(OutputStream, &str),
    pub work_dir: &'a Path,
}

#[derive(Clone, Copy)]
pub(crate) enum OutputStream {
    Stdout,
    Stderr,
}

/// Where [`run_checks`] hands each check's label and outcome. Its `Err` stops
/// the run; an `Ok` for a failed check only records it.
pub(crate) type CheckSink<'s> = dyn FnMut(&'static str, Result<()>) -> Result<()> + 's;

/// The label of the impact-selected tests, whose failure a dispute names.
pub(crate) const IMPACT_TESTS_LABEL: &str = "impact-tests";

/// The label of the frozen-contract check: one outcome for every contract and
/// frozen-file drift, so a record of a failed completion names no single contract.
pub(crate) const CONTRACTS_LABEL: &str = "contracts";

/// The label of frozen-file drift found without running a contract: by the
/// static gates, and beside the per-contract outcomes of a contracts check.
pub(crate) const FROZEN_FILES_LABEL: &str = "frozen-files";

impl VerificationChecks<'_> {
    /// Confinement level for the plan-authored commands these checks run:
    /// the stage's own override, else the plan-level default, else `Confined`.
    fn command_confinement(&self) -> CommandConfinement {
        resolve_confinement(
            self.stage.sandbox.command_confinement,
            plan_confinement(self.work_dir),
        )
    }
}

/// Where a completion's impact gate leaves the files it vouches for.
#[derive(Debug, Default)]
pub(crate) struct VouchSlot {
    files: Mutex<Option<BTreeSet<String>>>,
}

impl VouchSlot {
    pub(crate) fn set(&self, files: BTreeSet<String>) {
        *self.lock() = Some(files);
    }

    /// `None` when the impact gate did not run, failed, was not conclusive, or the value
    /// has been taken already.
    pub(crate) fn take(&self) -> Option<BTreeSet<String>> {
        self.lock().take()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<BTreeSet<String>>> {
        // A poisoned slot still holds a whole value: `set` and `take` cannot panic midway.
        self.files.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Run every check that applies to the stage, handing each one's label and
/// outcome to `sink`, which decides whether a failure stops the run.
pub(crate) fn run_checks(checks: &VerificationChecks<'_>, sink: &mut CheckSink<'_>) -> Result<()> {
    run_checks_with(checks, sink, None)
}

/// `run_checks`, with the impact gate's vouched set left in `slot`.
pub(crate) fn run_checks_with(
    checks: &VerificationChecks<'_>,
    sink: &mut CheckSink<'_>,
    slot: Option<&VouchSlot>,
) -> Result<()> {
    let repo_root = crate::fs::work_dir::WorkDir::new(checks.work_dir)?
        .main_project_root()
        .context("completion repository is unavailable")?;
    let base_branch = crate::fs::resolve_target_branch_from_config(checks.work_dir, &repo_root)?;
    if let Some(root) = checks.worktree_root {
        sink(
            "knowledge",
            knowledge::check(root, &repo_root, &base_branch, checks.stage),
        )?;
    }
    let definition = plan::load_optional(checks.stage_id, checks.work_dir, checks.expected_policy)?;
    if let Some(goal) = definition.as_ref().filter(|goal| goal.has_checks()) {
        sink("goal-backward", run_goal_checks(checks, goal))?;
    }
    if checks.stage.plan_version == 2 {
        complete_verification_v2::run_v2_with(checks, &base_branch, sink, slot)?;
    }
    let after_stage = definition.as_ref().map_or(&[][..], LoadedGoal::after_stage);
    if !after_stage.is_empty() {
        sink("after-stage", run_after_checks(checks, after_stage))?;
    }
    let Some(worktree_root) = checks.worktree_root else {
        return Ok(());
    };
    sink(
        "unwired",
        run_unwired_check(checks, worktree_root, &base_branch),
    )?;
    sink(
        "duplicates",
        run_duplicate_check(checks, worktree_root, &base_branch),
    )?;
    if checks.stage.stage_type == StageType::IntegrationVerify {
        (checks.emit)(
            OutputStream::Stdout,
            "Running aggregated wiring re-verification...",
        );
        let checked = aggregated::aggregated_wiring(checks, worktree_root);
        sink("aggregated-wiring", checked)?;
    }
    Ok(())
}

fn run_goal_checks(checks: &VerificationChecks<'_>, goal: &LoadedGoal) -> Result<()> {
    (checks.emit)(
        OutputStream::Stdout,
        "Running goal-backward verification...",
    );
    let verification_dir = checks.acceptance_dir.unwrap_or(Path::new("."));
    let result = goal.run(
        verification_dir,
        checks.worktree_root,
        checks.stage.plan_version,
    )?;
    if result.is_passed() {
        (checks.emit)(OutputStream::Stdout, "Goal-backward verification passed!");
        return Ok(());
    }
    for gap in result.gaps() {
        (checks.emit)(
            OutputStream::Stderr,
            &format!("  ✗ {:?}: {}", gap.gap_type, gap.description),
        );
        (checks.emit)(OutputStream::Stderr, &format!("    → {}", gap.suggestion));
    }
    Err(CompletionFailure::GoalBackwardFailed {
        stage_id: checks.stage_id.to_string(),
        gaps: gap_list(result.gaps()),
    }
    .into())
}

/// `: <gap>; <gap>` naming each gap, so a failure read from its message
/// alone (a host job's outcome) still says what is missing.
fn gap_list(gaps: &[VerificationGap]) -> String {
    if gaps.is_empty() {
        return String::new();
    }
    let descriptions: Vec<&str> = gaps.iter().map(|gap| gap.description.as_str()).collect();
    format!(": {}", descriptions.join("; "))
}

fn run_after_checks(checks: &VerificationChecks<'_>, after_stage: &[TruthCheck]) -> Result<()> {
    (checks.emit)(OutputStream::Stdout, "Running after-stage verification...");
    let verification_dir = checks.acceptance_dir.unwrap_or(Path::new("."));
    let confinement = checks.command_confinement();
    let cache = confined_stage_cache(checks.work_dir, checks.stage_id, confinement)?;
    let gaps = crate::verify::before_after::run_after_stage_checks(
        after_stage,
        verification_dir,
        checks.worktree_root,
        confinement,
        cache.as_ref(),
    )?;
    if gaps.is_empty() {
        (checks.emit)(OutputStream::Stdout, "After-stage verification passed!");
        return Ok(());
    }
    for gap in &gaps {
        (checks.emit)(
            OutputStream::Stderr,
            &format!("  ✗ After-stage: {}", gap.description),
        );
        (checks.emit)(OutputStream::Stderr, &format!("    → {}", gap.suggestion));
    }
    bail!(
        "After-stage verification failed for stage '{}'{}",
        checks.stage_id,
        gap_list(&gaps)
    )
}

fn run_unwired_check(
    checks: &VerificationChecks<'_>,
    worktree_root: &Path,
    base_branch: &str,
) -> Result<()> {
    let result = match detect_unwired_files(worktree_root, base_branch) {
        Ok(result) => result,
        Err(error) => {
            fail_closed_or_warn(checks, "Wiring detection", error)?;
            return Ok(());
        }
    };
    if result.unwired_files.is_empty() {
        return Ok(());
    }
    if has_downstream_dependents(checks.stage_id, checks.work_dir) {
        verify_downstream_memory(checks, &result.unwired_files)
    } else {
        report_unwired_leaf(checks, &result.unwired_files)
    }
}

fn verify_downstream_memory(checks: &VerificationChecks<'_>, files: &[UnwiredFile]) -> Result<()> {
    (checks.emit)(
        OutputStream::Stderr,
        &format!("Warning: {} potentially unwired file(s):", files.len()),
    );
    report_unwired_files(checks, files);
    if memory_covers_unwired(checks.stage_id, files, checks.work_dir) {
        (checks.emit)(
            OutputStream::Stdout,
            "Unwired files found but memory notes cover downstream wiring plan.",
        );
        return Ok(());
    }
    (checks.emit)(
        OutputStream::Stderr,
        "New files are not wired and no memory notes explain downstream wiring.",
    );
    bail!("Unwired files detected with no memory notes for downstream wiring")
}

fn report_unwired_leaf(checks: &VerificationChecks<'_>, files: &[UnwiredFile]) -> Result<()> {
    (checks.emit)(
        OutputStream::Stderr,
        "ERROR: Unwired files in leaf stage (no downstream dependents):",
    );
    report_unwired_files(checks, files);
    bail!(
        "Unwired files detected in leaf stage '{}'. Wire them or remove them.",
        checks.stage_id
    )
}

fn report_unwired_files(checks: &VerificationChecks<'_>, files: &[UnwiredFile]) {
    for file in files {
        (checks.emit)(
            OutputStream::Stderr,
            &format!(
                "  - {} (importable as '{}')",
                file.path, file.importable_name
            ),
        );
    }
}

fn run_duplicate_check(
    checks: &VerificationChecks<'_>,
    worktree_root: &Path,
    base_branch: &str,
) -> Result<()> {
    let duplicates = match detect_duplicate_symbols(worktree_root, base_branch) {
        Ok(duplicates) => duplicates,
        Err(error) => return fail_closed_or_warn(checks, "Duplicate-symbol detection", error),
    };
    if !duplicates.is_empty() {
        (checks.emit)(
            OutputStream::Stdout,
            "Potential duplicate symbols detected:",
        );
    }
    for duplicate in duplicates {
        (checks.emit)(
            OutputStream::Stdout,
            &format!(
                "  Warning: New {} '{}' in {}:{} may duplicate existing '{}' in {}:{}",
                duplicate.symbol_type,
                duplicate.symbol_name,
                duplicate.new_file,
                duplicate.new_line,
                duplicate.symbol_name,
                duplicate.existing_file,
                duplicate.existing_line
            ),
        );
    }
    Ok(())
}

fn fail_closed_or_warn(
    checks: &VerificationChecks<'_>,
    label: &str,
    error: anyhow::Error,
) -> Result<()> {
    if checks.fail_closed {
        bail!("{label} could not run, so the completion fails: {error}");
    }
    (checks.emit)(
        OutputStream::Stderr,
        &format!("Warning: {label} skipped: {error}"),
    );
    Ok(())
}

fn has_downstream_dependents(stage_id: &str, work_dir: &Path) -> bool {
    crate::fs::stage_store::list_all_stages(work_dir)
        .map(|stages| {
            stages
                .iter()
                .any(|stage| stage.dependencies.iter().any(|id| id == stage_id))
        })
        .unwrap_or(false)
}

fn memory_covers_unwired(stage_id: &str, files: &[UnwiredFile], work_dir: &Path) -> bool {
    let path = work_dir.join("memory").join(format!("{stage_id}.md"));
    let Ok(content) = std::fs::read_to_string(path).map(|content| content.to_lowercase()) else {
        return false;
    };
    let has_context = [
        "wire",
        "wiring",
        "register",
        "mount",
        "import",
        "downstream",
        "integrate",
    ]
    .iter()
    .any(|keyword| content.contains(keyword));
    has_context
        || files.iter().any(|file| {
            content.contains(&file.importable_name.to_lowercase())
                || content.contains(&file.path.to_lowercase())
        })
}

fn load_parsed_plan(work_dir: &Path) -> Result<Option<ParsedPlan>> {
    let Some(plan_path) = crate::fs::resolve_source_path(work_dir)? else {
        return Ok(None);
    };
    parse_plan(&plan_path).map(Some)
}
