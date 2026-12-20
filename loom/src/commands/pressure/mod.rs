//! `loom pressure` — Claude, Codex and agy plan pressure-testing driver.
//!
//! Each round runs independent pressure-tests **concurrently**: Claude
//! `/pressure` in the foreground (interactive, the user watches it), Codex
//! `$pressure` in the background (its noisy event stream captured to a log
//! file) and a read-only agy review whose answer loom saves beside the plan.
//! Once all finish, Claude `/address` folds the written reviews back into the
//! plan. Both review files are deleted at the start of every round so a failed
//! review can never leave `/address` reading a stale one, plus once more after
//! all rounds as cleanup. A round that leaves no review skips `/address`; a
//! host without Codex or its pressure skill runs no Codex review, and a host
//! without the agy lane, or a plan outside the repository, runs no agy review.
//!
//! ## Why Claude runs in the foreground (and how it auto-exits)
//!
//! Claude Code enters its non-interactive (`-p`) path whenever stdout is not
//! a TTY, and the session stops being interactive. So Claude's stdout MUST
//! stay the real terminal; it cannot be captured or backgrounded. Interactive
//! Claude also never exits on its own after a slash command. We therefore
//! mirror how the loom daemon terminates a session: the agent signals
//! completion (here, by creating a marker file as its final action, injected
//! via `--append-system-prompt`), the driver watches for that marker, and
//! then SIGTERMs the now-idle session. If the marker never appears the user
//! can still exit manually, exactly as before.
//!
//! The marker lives under `<repo>/.loom/work/pressure/`, NOT `std::env::temp_dir()`:
//! Claude is spawned with `--permission-mode auto`, which sandboxes its Bash
//! tool with `/tmp` mounted read-only, so a temp-dir marker could never be
//! created and the driver would poll forever. The repo working tree is the
//! sandbox's writable root (the child's cwd is `repo_root`), so the marker is
//! re-homed there instead.

use anyhow::{Context, Result};
use colored::Colorize;
use std::path::Path;
use std::time::Duration;

use crate::claude::find_claude_path;
use crate::cli::types_pressure::PressureArgs;
use crate::user_config::UserConfig;

mod agy;
#[cfg(test)]
mod agy_tests;
#[cfg(all(test, unix))]
mod dispatch_tests;
mod dry_run;
#[cfg(test)]
mod fallback_contract_tests;
mod paths;
mod spawn;
mod terminal;

use crate::pressure::agy_env;
use crate::pressure::agy_review::agy_plan_visible;
use crate::pressure::availability::CodexAvailability;
use crate::pressure::codex_run::CodexRetirement;
use crate::pressure::models::resolve_step_timeout;
use crate::pressure::models::{project_pressure_config, resolve_rounds, PressureModels};
use crate::pressure::paths::{agy_report_path, codex_report_path, resolve_plan_path, ResolvedPlan};
use crate::pressure::{plan_steps, PipelineInput, PipelineOutcome};
use agy::{AgyPlan, AgyReviewer, AgyStopSlot};
use paths::{claude_marker_path, codex_log_path, resolve_repo_root};
use terminal::{interrupted_notice, retire_on_signal, TerminalDriver};

/// Everything the preview, and a run, is built from.
pub(super) struct DryRun<'a> {
    pub rounds: u32,
    pub invocation: &'a str,
    pub report: &'a Path,
    pub repo_root: &'a Path,
    pub marker: &'a Path,
    pub codex_log: &'a Path,
    pub models: &'a PressureModels,
    pub codex: &'a CodexAvailability,
    /// The loom binary the marker hook names in the printed claude argv.
    pub loom_bin: &'a Path,
    /// The agy review written by loom beside the plan.
    pub agy_report: &'a Path,
    /// Whether the agy review runs, decided once for the preview and the run.
    agy: &'a AgyPlan,
}

/// Render the exact commands `--dry-run` would execute.
///
/// Uses the same `claude_args`/`codex_args` builders as the real spawns, so
/// the preview can never diverge from what actually runs.
fn render_dry_run(run: &DryRun<'_>) -> String {
    let mut out = dry_run::header(run);
    let codex = run.codex.path().is_some();
    let steps = plan_steps(
        run.rounds,
        run.invocation,
        run.report,
        run.agy_report,
        codex,
        run.agy.label().is_some(),
    );
    for (n, step) in steps.into_iter().enumerate() {
        dry_run::push_step(&mut out, n + 1, step, run);
    }
    out
}

/// Print the pressure run's header: round count and target, the reviewers when
/// agy is among them, then the per-role model selection. Split out of
/// [`execute`] purely to keep that function under the maintainability line limit.
fn print_run_header(rounds: u32, invocation: &str, driver: &TerminalDriver<'_>) {
    let codex_ready = driver.codex_path.is_some();
    let agy = driver.agy.as_ref().map(|agy| agy.label.as_str());
    println!(
        "{} {} round(s) on {}",
        "→".cyan().bold(),
        rounds,
        invocation.cyan()
    );
    if agy.is_some() {
        println!(
            "{} reviewers: {}",
            "→".cyan().bold(),
            dry_run::agy_reviewers_line(codex_ready)
        );
    }
    println!(
        "{} models: {}\n",
        "→".cyan().bold(),
        dry_run::models_line(driver.models, codex_ready, agy)
    );
}

/// Plain terminal outcome lines; the printer colours only their markers.
fn outcome_lines(outcome: &PipelineOutcome, plan: &str) -> Vec<String> {
    match outcome {
        PipelineOutcome::Recorded { line } => vec![
            "✓ Pressure test complete.".to_string(),
            format!("✓ recorded in {plan}: {line}"),
        ],
        PipelineOutcome::RecordSkipped { line, .. } => vec![format!(
            "! {plan} is no longer at the path the run started with; not recorded: {line}"
        )],
        PipelineOutcome::Stopped { .. } => Vec::new(),
    }
}

fn print_outcome(outcome: &PipelineOutcome, plan: &str) {
    let lines = outcome_lines(outcome, plan);
    if !lines.is_empty() {
        println!();
    }
    for line in lines {
        print_marked(&line);
    }
}

/// Print `line`, colouring its leading marker: `!` yellow, `→` cyan, any other green.
fn print_marked(line: &str) {
    let (marker, text) = line.split_once(' ').unwrap_or(("", line));
    let marker = match marker {
        "!" => marker.yellow().bold(),
        "→" => marker.cyan().bold(),
        _ => marker.green().bold(),
    };
    println!("{marker} {text}");
}

fn run_terminal_pipeline(
    driver: &mut TerminalDriver<'_>,
    rounds: u32,
    resolved: &ResolvedPlan,
    agy_report: &Path,
) -> Result<()> {
    let codex = driver.codex_path.is_some();
    let agy = driver.agy.is_some();
    crate::utils::print_logo_header("Pressure Test");
    print_run_header(rounds, &resolved.invocation, driver);
    let input = PipelineInput {
        rounds,
        invocation: &resolved.invocation,
        report: driver.report,
        plan_path: &resolved.fs_path,
        claude_model: &driver.models.claude,
        today: chrono::Local::now().date_naive(),
        codex,
        agy_report,
        agy,
    };
    let outcome = crate::pressure::run_pipeline(driver, &input)?;
    print_outcome(&outcome, &resolved.invocation);
    Ok(())
}

/// Execute the pressure pipeline.
pub fn execute(args: PressureArgs) -> Result<()> {
    let repo_root = resolve_repo_root()?;
    let repo_root = repo_root.canonicalize().unwrap_or(repo_root);
    let project = project_pressure_config(&repo_root);
    let user = UserConfig::load();
    let models = PressureModels::resolve(args.models, &project, &user);
    let resolved = resolve_plan_path(&args.plan, &repo_root)?;
    // A pair the model does not offer fails the run, the dry run included, whatever the lane.
    let agy = AgyPlan::decide(
        &models,
        agy_env::agy_lane(),
        agy_plan_visible(&repo_root, &resolved.fs_path),
    )?;
    let report = codex_report_path(&resolved.fs_path);
    let agy_report = agy_report_path(&resolved.fs_path);
    let marker = claude_marker_path(&repo_root);
    let codex_log = codex_log_path(&repo_root);
    let codex = agy_env::codex_availability();
    let loom_bin = crate::host_verify::runner::installed_binary(
        std::env::current_exe().context("cannot resolve the loom binary")?,
    );
    let run = DryRun {
        rounds: resolve_rounds(args.rounds, &project, &user),
        invocation: &resolved.invocation,
        report: &report,
        repo_root: &repo_root,
        marker: &marker,
        codex_log: &codex_log,
        models: &models,
        codex: &codex,
        loom_bin: &loom_bin,
        agy_report: &agy_report,
        agy: &agy,
    };

    if args.dry_run {
        print!("{}", render_dry_run(&run));
        return Ok(());
    }
    run_live(&run, &resolved, resolve_step_timeout(&project, &user))
}

/// Spawn the sessions `run` describes; an agy review is bounded by `agy_timeout`.
fn run_live(run: &DryRun<'_>, resolved: &ResolvedPlan, agy_timeout: Duration) -> Result<()> {
    if let Some(dir) = run.codex_log.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    }
    let claude_path = find_claude_path()?;
    let agy_runs = run.agy.label().is_some();
    let notices = [
        dry_run::codex_notice(run.codex, agy_runs),
        run.agy.skip_notice(),
    ];
    for notice in notices.into_iter().flatten() {
        println!("{} {notice}", "!".yellow().bold());
    }
    let retirement = CodexRetirement::default();
    let slot = AgyStopSlot::default();
    let codex_review = run.codex.path().map(|_| run.report);
    let agy_review = agy_runs.then_some(run.agy_report);
    retire_on_signal(
        retirement.clone(),
        slot.clone(),
        interrupted_notice(&resolved.invocation, codex_review, agy_review),
    )?;
    let agy = run.agy.label().map(|label| AgyReviewer {
        model: run.models.agy.clone(),
        effort: run.models.agy_effort.clone(),
        label: label.to_owned(),
        timeout: agy_timeout,
        report: run.agy_report.to_path_buf(),
        spawn: agy_env::agy_spawn(),
        slot,
    });
    let mut driver = TerminalDriver {
        claude_path: &claude_path,
        codex_path: run.codex.path(),
        repo_root: run.repo_root,
        marker: run.marker,
        codex_log: run.codex_log,
        report: run.report,
        models: run.models,
        loom_bin: run.loom_bin,
        retirement,
        agy,
    };
    run_terminal_pipeline(&mut driver, run.rounds, resolved, run.agy_report)
}

#[cfg(test)]
mod tests;
