//! `loom check --static`: the gates that only read the tree, run in the
//! calling process (a session or the operator's shell). No criterion command
//! runs, no host job is submitted and no certified pass is recorded.

use std::path::Path;

use anyhow::{bail, Result};

use crate::commands::stage::acceptance_runner::StageExecutionPaths;
use crate::models::stage::Stage;
use crate::verify::completion::static_gates::run_static;
use crate::verify::completion::{OutputStream, VerificationChecks};

pub(crate) struct StaticReport {
    pub(crate) lines: Vec<String>,
    pub(crate) failed: usize,
}

/// Run the static gates for `stage` over `paths` and render the result. The
/// report lines are returned, not printed; a gate's own detail still prints.
pub(crate) fn report(
    stage: &Stage,
    paths: &StageExecutionPaths,
    work_dir: &Path,
) -> Result<StaticReport> {
    let checks = VerificationChecks {
        stage,
        stage_id: &stage.id,
        acceptance_dir: paths.acceptance_dir.as_deref(),
        worktree_root: paths.worktree_root.as_deref(),
        daemon_gates: false,
        fail_closed: false,
        cache: None,
        expected_policy: None,
        emit: print_detail,
        work_dir,
    };
    let mut lines = Vec::new();
    let outcome = run_static(&checks, &mut |label, checked| {
        lines.push(match checked {
            Ok(()) => format!("  ✓ {label}"),
            Err(error) => format!("  ✗ {label}: {error:#}"),
        });
        Ok(())
    })?;
    lines.extend(outcome.notes.iter().map(|note| format!("  - {note}")));
    Ok(StaticReport {
        lines,
        failed: outcome.failed,
    })
}

/// [`report`], printed, then an error naming the number of gates with gaps.
pub(super) fn run(stage: &Stage, paths: &StageExecutionPaths, work_dir: &Path) -> Result<()> {
    let stage_id = &stage.id;
    println!("Static gates for '{stage_id}':");
    let report = report(stage, paths, work_dir)?;
    for line in &report.lines {
        println!("{line}");
    }
    let failed = report.failed;
    if failed > 0 {
        bail!("{failed} static gate(s) found gaps; fix them before `loom stage complete`");
    }
    println!(
        "Static gates passed. No certified pass is recorded: run `loom check {stage_id}` for the \
         full gate."
    );
    Ok(())
}

fn print_detail(stream: OutputStream, line: &str) {
    match stream {
        OutputStream::Stdout => println!("{line}"),
        OutputStream::Stderr => eprintln!("{line}"),
    }
}

#[cfg(test)]
#[path = "verify_static_tests.rs"]
mod tests;
