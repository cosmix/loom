//! `loom stage review status`: a stage's recorded review rounds, its open
//! findings, and per-file review coverage (DESIGN D12). The main agent pastes
//! this output into the next reviewer's brief.

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

use crate::commands::hook::reviewer_model;
use crate::fs::stage_store::load_stage;
use crate::git::worktree::find_repo_root_from_cwd;
use crate::models::review::OpenFinding;
use crate::models::stage::Stage;
use crate::utils::text::single_line;
use crate::verify::review::coverage::{self, Coverage, DueReason, Exempt};
use crate::verify::review::fingerprint::{self, ChangeFingerprint};
use crate::verify::review::gate::harvest_hint;
use crate::verify::review::store::{self, ReviewRound};

use super::acceptance_runner::resolve_stage_execution_paths;

/// `loom stage review status <stage-id>`.
pub fn review_status(stage_id: String) -> Result<()> {
    let work_dir = crate::commands::common::work_dir_path()?;
    let stage = load_stage(&stage_id, &work_dir)?;
    let rounds = store::load_rounds(&work_dir, &stage_id)?;
    let open = store::open_findings(&work_dir, &stage_id)?;

    print_rounds(&stage_id, &rounds);
    if let Some(hint) = harvest_hint(&work_dir, &stage_id, rounds.len()) {
        println!("{hint}");
    }
    println!();
    print_open_findings(&open);
    println!();
    println!("{}", review_budget_line(&work_dir, &stage)?);
    println!(
        "{}",
        reviewer_model::next_reviewer_status(&work_dir, &stage_id)
    );
    match current_fingerprint(&work_dir, &stage) {
        Ok((current, note)) => {
            if let Some(note) = note {
                println!("Note: {}", single_line(&note));
            }
            print_coverage(&stage, &work_dir, &rounds, &current);
        }
        Err(error) => println!(
            "Current fingerprint: unavailable ({})",
            single_line(&format!("{error:#}"))
        ),
    }
    Ok(())
}

/// The review rounds counted since the stage's last release, against the cap.
fn review_budget_line(work_dir: &Path, stage: &Stage) -> Result<String> {
    let released_at = stage.retry.review_release_at;
    let churn = crate::verify::review::churn::load_review_churn(work_dir, &stage.id, released_at)?;
    Ok(churn.budget_line())
}

/// The worktree's change fingerprint against the base the review gate uses,
/// as the loom daemon computes it. Inside a sandbox that may not reach a
/// running daemon it is this process's own view, with the note saying so
/// (`fingerprint::compute_or_local`).
fn current_fingerprint(
    work_dir: &Path,
    stage: &Stage,
) -> Result<(ChangeFingerprint, Option<String>)> {
    let (worktree, target) = stage_worktree_and_target(work_dir, stage)?;
    fingerprint::compute_or_local(&worktree, &target)
}

/// The stage's worktree and the target branch the completion gates diff it
/// against, resolved from the CWD's repository root as `loom stage complete`
/// resolves it, so the `loom stage review` commands and completion agree.
pub(crate) fn stage_worktree_and_target(
    work_dir: &Path,
    stage: &Stage,
) -> Result<(PathBuf, String)> {
    let worktree = resolve_stage_execution_paths(stage)?
        .worktree_root
        .with_context(|| format!("stage '{}' has no worktree", stage.id))?;
    let cwd = std::env::current_dir().context("Failed to get current directory")?;
    let repo_root = find_repo_root_from_cwd(&cwd).unwrap_or(cwd);
    let target = crate::fs::resolve_target_branch_from_config(work_dir, &repo_root)?;
    Ok((worktree, target))
}

fn print_rounds(stage_id: &str, rounds: &[ReviewRound]) {
    if rounds.is_empty() {
        println!("No review round is recorded for stage '{stage_id}'.");
        return;
    }
    println!("Review rounds of stage '{stage_id}':");
    for round in rounds {
        let malformed = round
            .malformed
            .as_deref()
            .map(|reason| format!("  malformed: {}", single_line(reason)))
            .unwrap_or_default();
        let scope = scope_label(round).unwrap_or_default();
        println!(
            "  round {}  {}  findings={}{scope}{malformed}",
            round.round,
            round.fingerprint,
            round.findings.len()
        );
    }
}

/// Scope paths a round's line names before eliding the rest.
const MAX_SCOPE_PATHS: usize = 5;

/// The suffix of a scoped round's line; none for a round of the whole change.
fn scope_label(round: &ReviewRound) -> Option<String> {
    let scope = round.scope.as_ref()?;
    let mut label = if scope.is_empty() {
        "  scoped to no changed file".to_string()
    } else {
        let mut paths: Vec<String> = scope
            .iter()
            .take(MAX_SCOPE_PATHS)
            .map(|p| single_line(p))
            .collect();
        if scope.len() > MAX_SCOPE_PATHS {
            paths.push("...".to_string());
        }
        format!("  scoped to {} file(s): {}", scope.len(), paths.join(", "))
    };
    if !round.dropped_scope.is_empty() {
        let paths: Vec<String> = round.dropped_scope.iter().map(|p| single_line(p)).collect();
        label.push_str(&format!("  unchanged scope paths: {}", paths.join(", ")));
    }
    Some(label)
}

fn print_open_findings(open: &[OpenFinding]) {
    if open.is_empty() {
        println!("Open findings: none");
        return;
    }
    println!("Open findings:");
    for item in open {
        let finding = &item.finding;
        let carried = item
            .origin_stage
            .as_deref()
            .map(|origin| format!("  (carried from {origin})"))
            .unwrap_or_default();
        println!(
            "  {}  {}  {}:{}  {}{carried}",
            item.id,
            single_line(&finding.severity),
            single_line(&finding.file),
            finding.line,
            single_line(&finding.claim)
        );
        for (label, value) in [("scenario", &finding.scenario), ("rule", &finding.rule)] {
            if let Some(value) = value.as_deref().filter(|value| !value.trim().is_empty()) {
                println!("      {label}: {}", single_line(value));
            }
        }
    }
}

/// The worktree's current fingerprint, unscoped round status, and per-file
/// review coverage.
fn print_coverage(
    stage: &Stage,
    work_dir: &Path,
    rounds: &[ReviewRound],
    current: &ChangeFingerprint,
) {
    for line in coverage_report(stage, work_dir, rounds, current) {
        println!("{line}");
    }
}

/// The lines [`print_coverage`] prints, as data: the current fingerprint, the
/// latest consistent unscoped round, each file still due for review with its
/// reason, any moved-base comparison error, and each covered or exempt file.
fn coverage_report(
    stage: &Stage,
    work_dir: &Path,
    rounds: &[ReviewRound],
    current: &ChangeFingerprint,
) -> Vec<String> {
    let exempt = Exempt::for_stage(stage, work_dir, rounds, current);
    let mut due = Vec::new();
    let mut covered = Vec::new();
    for entry in coverage::file_coverage(rounds, current, &exempt) {
        let path = single_line(&entry.path);
        match entry.coverage {
            Coverage::Due(reason) => due.push(format!("  {path}  {}", due_reason_label(reason))),
            Coverage::Covered { round } => covered.push(format!("  {path}  round {round}")),
            Coverage::Prose => covered.push(format!("  {path}  prose")),
            Coverage::Frozen => covered.push(format!("  {path}  frozen")),
        }
    }

    let mut lines = vec![
        format!("Current fingerprint: {}", current.value),
        unscoped_round_line(rounds),
    ];
    if due.is_empty() {
        lines.push("Files due for review: none".to_string());
    } else {
        lines.push(format!("Files due for review: {}", due.len()));
        lines.extend(due);
    }
    append_base_move_notes(&mut lines, &exempt, &current.base);
    if !covered.is_empty() {
        lines.push("Files covered:".to_string());
        lines.extend(covered);
    }
    lines
}

fn unscoped_round_line(rounds: &[ReviewRound]) -> String {
    if let Some(round) = coverage::latest_full(rounds) {
        format!("Unscoped round: round {}", round.round)
    } else if rounds.iter().any(ReviewRound::is_full) {
        "Unscoped round: none whose files hash to its fingerprint".to_string()
    } else {
        "Unscoped round: none (the gate needs one well-formed round without a scope)".to_string()
    }
}

fn due_reason_label(reason: DueReason) -> &'static str {
    match reason {
        DueReason::Unreviewed => "changed since the rounds that reviewed it",
        DueReason::TargetChanged => "also changed on the target branch",
        DueReason::NoLongerChanged => {
            "no longer changed by the stage; only an unscoped round covers it"
        }
    }
}

fn append_base_move_notes(lines: &mut Vec<String>, exempt: &Exempt, current_base: &str) {
    let current_base = single_line(current_base);
    for (base, outcome) in &exempt.moves {
        if let Err(error) = outcome {
            lines.push(format!(
                "Note: the base commit moved from {} to {current_base} and the bases could not \
                 be compared: {}",
                single_line(base),
                single_line(error)
            ));
        }
    }
}

#[cfg(test)]
#[path = "."]
mod tests {
    use super::*;

    #[test]
    fn labels_dropped_paths_and_empty_scope() {
        let mut round: ReviewRound = serde_json::from_value(serde_json::json!({
            "version": 1, "round": 1, "agent_id": "a", "harvested_at": "2026-01-01T00:00:00Z",
            "fingerprint": "hash", "files": {}, "scope": [], "malformed": null,
            "findings": [], "resolved": [], "unresolved": [], "suggestion_memory_ids": [],
            "dropped_scope": ["unchanged.txt"]
        }))
        .unwrap();
        assert_eq!(
            scope_label(&round).as_deref(),
            Some("  scoped to no changed file  unchanged scope paths: unchanged.txt")
        );
        round.scope = Some(vec!["changed.txt".into()]);
        assert_eq!(
            scope_label(&round).as_deref(),
            Some("  scoped to 1 file(s): changed.txt  unchanged scope paths: unchanged.txt")
        );
    }

    fn coverage_report(rounds: &[ReviewRound], current: &ChangeFingerprint) -> Vec<String> {
        let work_dir = tempfile::TempDir::new().unwrap();
        let stage = Stage {
            id: "s1".to_string(),
            ..Stage::default()
        };
        super::coverage_report(&stage, work_dir.path(), rounds, current)
    }

    #[path = "review_status_tests.rs"]
    mod cases;
}
