//! `loom stage review status`: a stage's recorded review rounds, its open
//! findings, and what changed since the latest round (DESIGN D12). The main
//! agent pastes this output into the next reviewer's brief.

use anyhow::{Context, Result};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::commands::hook::reviewer_model;
use crate::fs::stage_store::load_stage;
use crate::git::worktree::find_repo_root_from_cwd;
use crate::models::review::OpenFinding;
use crate::models::stage::Stage;
use crate::utils::text::single_line;
use crate::verify::review::fingerprint::{self, ChangeFingerprint};
use crate::verify::review::gate::{self, harvest_hint};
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
            print_freshness(&stage, &work_dir, &rounds, &current);
            print_base_move_cover(&stage, &work_dir, &rounds, &current);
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
    let mut paths: Vec<String> = scope
        .iter()
        .take(MAX_SCOPE_PATHS)
        .map(|path| single_line(path))
        .collect();
    if scope.len() > MAX_SCOPE_PATHS {
        paths.push("...".to_string());
    }
    Some(format!(
        "  scoped to {} file(s): {}",
        scope.len(),
        paths.join(", ")
    ))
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

/// Whether the latest round saw the current changes, and which files differ
/// from the latest well-formed unscoped round.
fn print_freshness(
    stage: &Stage,
    work_dir: &Path,
    rounds: &[ReviewRound],
    current: &ChangeFingerprint,
) {
    for line in freshness_report(stage, work_dir, rounds, current) {
        println!("{line}");
    }
}

/// A note when the latest well-formed unscoped round matches no fingerprint but
/// still covers the worktree because only the merge base moved under the
/// reviewed changes, so the gate accepts it (`gate::round_covers`).
fn print_base_move_cover(
    stage: &Stage,
    work_dir: &Path,
    rounds: &[ReviewRound],
    current: &ChangeFingerprint,
) {
    let Some(round) = rounds.iter().rev().find(|round| round.counts_for_gate()) else {
        return;
    };
    if round.base != current.base
        && !gate::covers_review(round, current)
        && gate::round_covers(stage, work_dir, round, current)
    {
        println!(
            "Round {} still covers the worktree: the merge base moved, and the stage's \
             changes are the reviewed ones.",
            round.round
        );
    }
}

/// The lines [`print_freshness`] prints, as data: the current fingerprint,
/// the true latest round's match/malformed state, and the files changed
/// since the latest **well-formed unscoped** round — the same baseline the
/// review gate anchors on (`verify::review::gate::check`'s
/// `rounds.iter().rev().find(counts_for_gate)` selector), so a malformed or
/// scoped round never hides a diff the gate would still require a review of.
fn freshness_report(
    stage: &Stage,
    work_dir: &Path,
    rounds: &[ReviewRound],
    current: &ChangeFingerprint,
) -> Vec<String> {
    let mut lines = vec![format!("Current fingerprint: {}", current.value)];
    let latest = rounds.last();
    match latest {
        Some(round) => {
            let matches = if !gate::round_covers(stage, work_dir, round, current) {
                "no"
            } else if round.base == current.base && !gate::covers_review(round, current) {
                "yes (the only change is an accepted replacement of a frozen file)"
            } else {
                "yes"
            };
            lines.push(format!(
                "Latest round ({}) matches the current fingerprint: {matches}",
                round.round
            ));
            append_exempt_changes(&mut lines, round, current);
            if round.malformed.is_some() {
                lines.push(
                    "The latest round is malformed; the gate needs a well-formed round at the \
                     current fingerprint."
                        .to_string(),
                );
            } else if round.is_scoped() {
                lines.push(
                    "The latest round is scoped; the gate judges only a round of the whole \
                     change."
                        .to_string(),
                );
            }
        }
        None => lines.push("Latest round: none".to_string()),
    }

    lines.push("changed since last round:".to_string());
    let previous = diff_baseline(rounds, latest, &mut lines);
    let changed = fingerprint::changed_since(&previous, &current.files);
    if changed.is_empty() {
        lines.push("  (none)".to_string());
    }
    for path in changed {
        lines.push(format!("  {}", single_line(&path)));
    }
    lines
}

fn append_exempt_changes(
    lines: &mut Vec<String>,
    round: &ReviewRound,
    current: &ChangeFingerprint,
) {
    if round.fingerprint != current.value
        && crate::verify::review::gate::covers_review(round, current)
    {
        lines.push("Matches the worktree through prose changes alone:".to_string());
        for path in fingerprint::changed_since(&round.files, &current.files) {
            lines.push(format!("  {}", single_line(&path)));
        }
    }
}

/// Picks the diff baseline: the latest **well-formed unscoped** round's recorded
/// files, appending a note to `lines` about which round that is (or that
/// none is recorded, in which case every current file counts as changed).
fn diff_baseline(
    rounds: &[ReviewRound],
    latest: Option<&ReviewRound>,
    lines: &mut Vec<String>,
) -> BTreeMap<String, String> {
    let baseline = rounds.iter().rev().find(|round| round.counts_for_gate());
    match baseline {
        Some(round) => {
            if let Some(latest_round) = latest {
                if latest_round.round != round.round {
                    let kind = if latest_round.is_well_formed() {
                        "scoped"
                    } else {
                        "malformed"
                    };
                    lines.push(format!(
                        "  (round {} is {kind}; measured from round {}, the last unscoped \
                         well-formed round)",
                        latest_round.round, round.round
                    ));
                }
            }
            round.files.clone()
        }
        None => {
            lines.push(
                "  (no unscoped well-formed round is recorded; every current file counts as \
                 changed)"
                    .to_string(),
            );
            BTreeMap::new()
        }
    }
}

#[cfg(test)]
#[path = "."]
mod tests {
    use super::*;

    fn freshness_report(rounds: &[ReviewRound], current: &ChangeFingerprint) -> Vec<String> {
        let work_dir = tempfile::TempDir::new().unwrap();
        let stage = Stage {
            id: "s1".to_string(),
            ..Stage::default()
        };
        super::freshness_report(&stage, work_dir.path(), rounds, current)
    }

    #[path = "review_status_tests.rs"]
    mod cases;
}
