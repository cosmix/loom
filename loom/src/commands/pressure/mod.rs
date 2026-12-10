//! `loom pressure` — alternating Claude/Codex plan pressure-testing driver.
//!
//! Each round runs two independent pressure-tests **concurrently**: Claude
//! `/pressure` in the foreground (interactive, the user watches it) and
//! Codex `$pressure` in the background (its noisy event stream captured to
//! a log file). Once both finish, Claude `/address` folds Codex's written
//! review back into the plan. The Codex report is deleted at the start of
//! every round so a failed Codex write can never leave `/address` reading a
//! stale review, plus once more after all rounds as cleanup. A round that
//! leaves no review skips `/address`, and a host without Codex or its
//! pressure skill runs Claude `/pressure` alone.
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

use crate::claude::find_claude_path;
use crate::cli::types_pressure::PressureArgs;
use crate::user_config::UserConfig;

mod dry_run;
#[cfg(test)]
mod fallback_contract_tests;
mod paths;
mod spawn;
mod terminal;

use crate::pressure::availability::CodexAvailability;
use crate::pressure::codex_run::CodexRetirement;
use crate::pressure::models::{project_pressure_config, resolve_rounds, PressureModels};
use crate::pressure::paths::{codex_report_path, resolve_plan_path, ResolvedPlan};
use crate::pressure::{plan_steps, PipelineInput, PipelineOutcome};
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
}

/// Render the exact commands `--dry-run` would execute.
///
/// Uses the same `claude_args`/`codex_args` builders as the real spawns, so
/// the preview can never diverge from what actually runs.
fn render_dry_run(run: &DryRun<'_>) -> String {
    let mut out = dry_run::header(run);
    let codex = run.codex.path().is_some();
    let steps = plan_steps(run.rounds, run.invocation, run.report, codex);
    for (n, step) in steps.into_iter().enumerate() {
        dry_run::push_step(&mut out, n + 1, step, run);
    }
    out
}

/// Print the pressure run's header: round count and target, then the
/// per-role model selection. Split out of [`execute`] purely to keep that
/// function under the maintainability line limit.
fn print_run_header(rounds: u32, invocation: &str, models: &PressureModels, codex_ready: bool) {
    println!(
        "{} {} round(s) on {}",
        "→".cyan().bold(),
        rounds,
        invocation.cyan()
    );
    println!(
        "{} models: {}\n",
        "→".cyan().bold(),
        dry_run::models_line(models, codex_ready)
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
        let (marker, text) = line.split_once(' ').unwrap_or(("", &line));
        let marker = if marker == "!" {
            marker.yellow().bold()
        } else {
            marker.green().bold()
        };
        println!("{marker} {text}");
    }
}

fn run_terminal_pipeline(
    driver: &mut TerminalDriver<'_>,
    rounds: u32,
    resolved: &ResolvedPlan,
) -> Result<()> {
    let codex = driver.codex_path.is_some();
    crate::utils::print_logo_header("Pressure Test");
    print_run_header(rounds, &resolved.invocation, driver.models, codex);
    let input = PipelineInput {
        rounds,
        invocation: &resolved.invocation,
        report: driver.report,
        plan_path: &resolved.fs_path,
        claude_model: &driver.models.claude,
        today: chrono::Local::now().date_naive(),
        codex,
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
    let report = codex_report_path(&resolved.fs_path);
    let marker = claude_marker_path(&repo_root);
    let codex_log = codex_log_path(&repo_root);
    let codex = CodexAvailability::detect();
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
    };

    if args.dry_run {
        print!("{}", render_dry_run(&run));
        return Ok(());
    }
    run_live(&run, &resolved)
}

/// Spawn the sessions `run` describes.
fn run_live(run: &DryRun<'_>, resolved: &ResolvedPlan) -> Result<()> {
    if let Some(dir) = run.codex_log.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    }
    let claude_path = find_claude_path()?;
    if let Some(notice) = dry_run::codex_notice(run.codex) {
        println!("{} {notice}", "!".yellow().bold());
    }
    let retirement = CodexRetirement::default();
    let review = run.codex.path().map(|_| run.report);
    retire_on_signal(
        retirement.clone(),
        interrupted_notice(&resolved.invocation, review),
    )?;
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
    };
    run_terminal_pipeline(&mut driver, run.rounds, resolved)
}

#[cfg(test)]
mod tests;
