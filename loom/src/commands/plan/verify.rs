//! loom plan verify — validate a plan file without side effects.

use anyhow::{bail, Result};
use std::io::Write;
use std::path::Path;

use crate::plan_check::report::{verify_path, VerifyReport};

pub mod dry_run;
mod dry_run_breadth;
#[cfg(test)]
mod dry_run_breadth_contract_tests;
mod dry_run_classify;
mod dry_run_describe;
mod dry_run_exec;
mod human;
mod shape_print;
#[cfg(test)]
mod shape_print_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod warnings_tests;

fn should_fail(errors: usize, warnings: usize, strict: bool) -> bool {
    errors > 0 || (strict && warnings > 0)
}

fn emit_json(output: &VerifyReport) {
    match serde_json::to_string_pretty(output) {
        Ok(s) => println!("{s}"),
        Err(e) => eprintln!("JSON serialization error: {e}"),
    }
    let _ = std::io::stdout().flush();
}

/// `--dry-run`: run the criteria in a checkout of HEAD. A plan that already has
/// validation errors is not run; its criteria cannot be trusted to mean anything.
fn run_dry_run_when_sound(path: &Path, report: &mut VerifyReport) -> Result<()> {
    if report.stopped {
        return Ok(());
    }
    if !report.errors.is_empty() {
        let note = "dry run skipped: the plan has validation errors";
        report.notes.push(note.to_string());
        return Ok(());
    }
    dry_run::run_dry_run(path, report)
}

pub fn execute(path: &Path, strict: bool, json: bool, no_color: bool, dry_run: bool) -> Result<()> {
    if no_color {
        colored::control::set_override(false);
    }
    let mut report = verify_path(path).unwrap_or_else(VerifyReport::from);
    if dry_run {
        run_dry_run_when_sound(path, &mut report)?;
    }
    let total_errors = report.errors.len();
    let total_warnings = report.warnings.total();
    let failed = should_fail(total_errors, total_warnings, strict);
    if json {
        emit_json(&report);
        std::process::exit(i32::from(failed));
    }
    if report.stopped {
        // Validation never ran: the human output is only the reason it stopped.
        let message = report.errors.first().map_or("", |e| e.message.as_str());
        bail!("{message}");
    }
    human::print_human(&report, strict);
    if failed {
        bail!("Plan validation failed ({total_errors} error(s), {total_warnings} warning(s))");
    }
    Ok(())
}
