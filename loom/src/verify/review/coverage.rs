//! Per-file coverage from the last usable round that reviewed each path.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::base_move;
use super::fingerprint::{fingerprint_value, ChangeFingerprint};
use super::frozen_cover::{frozen_digests, only_intact_frozen};
use super::prose::is_prose;
use super::store::ReviewRound;
use crate::models::stage::Stage;
use crate::stage_service::observer::stage_worktree_and_target;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Exempt {
    /// Freeze-record digests keyed by worktree-relative path.
    pub frozen: BTreeMap<String, String>,
    /// Evidence or error for each usable round's moved merge base.
    pub moves: BTreeMap<String, Result<MovedBase, String>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MovedBase {
    /// Paths the target branch changed between that base and the current base.
    pub between: BTreeSet<String>,
    /// Current-base digests for dropped changes reviewed on that base and in
    /// `between`. A symlink, submodule, directory or oversized blob has no digest.
    pub held: BTreeMap<String, Option<String>>,
}

impl Exempt {
    pub fn for_stage(
        stage: &Stage,
        work_dir: &Path,
        rounds: &[ReviewRound],
        current: &ChangeFingerprint,
    ) -> Exempt {
        let frozen = frozen_digests(stage, work_dir).unwrap_or_default();
        let usable = usable_rounds(rounds);
        let mut bases: BTreeMap<&str, Vec<String>> = usable
            .iter()
            .filter(|round| base_move::moved(round, current))
            .map(|round| (round.base.as_str(), Vec::new()))
            .collect();
        if bases.is_empty() {
            return Exempt {
                frozen,
                moves: BTreeMap::new(),
            };
        }

        for (path, round, _) in dropped_changes(&usable, current) {
            if let Some(paths) = bases.get_mut(round.base.as_str()) {
                paths.push(path.clone());
            }
        }
        let worktree =
            stage_worktree_and_target(work_dir, stage).map_err(|error| format!("{error:#}"));
        let moves = bases
            .into_iter()
            .map(|(base, held_paths)| {
                let evidence = match &worktree {
                    Ok((repo, _)) => base_move::moved_base(repo, base, &current.base, &held_paths)
                        .map_err(|error| format!("{error:#}")),
                    Err(error) => Err(error.clone()),
                };
                (base.to_owned(), evidence)
            })
            .collect();
        Exempt { frozen, moves }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DueReason {
    Unreviewed,
    TargetChanged,
    NoLongerChanged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Coverage {
    Covered { round: u32 },
    Prose,
    Frozen,
    Due(DueReason),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileCoverage {
    pub path: String,
    pub coverage: Coverage,
}

/// Every path of `current.files` plus every `NoLongerChanged` path, sorted by path.
pub fn file_coverage(
    rounds: &[ReviewRound],
    current: &ChangeFingerprint,
    exempt: &Exempt,
) -> Vec<FileCoverage> {
    let usable = usable_rounds(rounds);
    let freeze_applies = latest_full(rounds).is_some_and(|round| round.base == current.base);
    let mut files: Vec<_> = current
        .files
        .iter()
        .map(|(path, digest)| {
            let coverage = if is_prose(path) {
                Coverage::Prose
            } else if freeze_applies
                && only_intact_frozen(std::slice::from_ref(path), &current.files, &exempt.frozen)
            {
                Coverage::Frozen
            } else {
                changed_coverage(path, digest, deciding_round(&usable, path), current, exempt)
            };
            FileCoverage {
                path: path.clone(),
                coverage,
            }
        })
        .collect();
    for (path, round, seen) in dropped_changes(&usable, current) {
        let carried = round.base != current.base
            && moved_evidence(exempt, &round.base).is_some_and(|evidence| {
                evidence.between.contains(path)
                    && evidence.held.get(path).and_then(Option::as_ref) == Some(seen)
            });
        if !carried {
            files.push(FileCoverage {
                path: path.clone(),
                coverage: Coverage::Due(DueReason::NoLongerChanged),
            });
        }
    }
    files.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    files
}

/// Paths whose coverage is due, sorted by path.
pub fn due_files(
    rounds: &[ReviewRound],
    current: &ChangeFingerprint,
    exempt: &Exempt,
) -> Vec<String> {
    file_coverage(rounds, current, exempt)
        .into_iter()
        .filter(|file| matches!(file.coverage, Coverage::Due(_)))
        .map(|file| file.path)
        .collect()
}

/// Whether the round has a base and its files hash to its recorded fingerprint.
pub fn consistent(round: &ReviewRound) -> bool {
    !round.base.is_empty() && fingerprint_value(&round.base, &round.files) == round.fingerprint
}

/// The last full, consistent round in slice order.
pub fn latest_full(rounds: &[ReviewRound]) -> Option<&ReviewRound> {
    rounds
        .iter()
        .rfind(|round| round.is_full() && consistent(round))
}

fn usable_rounds(rounds: &[ReviewRound]) -> Vec<&ReviewRound> {
    rounds
        .iter()
        .filter(|round| round.is_well_formed() && consistent(round))
        .collect()
}

fn deciding_round<'a>(usable: &[&'a ReviewRound], path: &str) -> Option<&'a ReviewRound> {
    // An unscoped round also reviews paths it saw unchanged.
    usable.iter().copied().rfind(|round| {
        round
            .scope
            .as_ref()
            .is_none_or(|scope| scope.iter().any(|file| file == path))
    })
}

fn dropped_changes<'a>(
    usable: &'a [&'a ReviewRound],
    current: &'a ChangeFingerprint,
) -> impl Iterator<Item = (&'a String, &'a ReviewRound, &'a String)> + 'a {
    let paths: BTreeSet<_> = usable
        .iter()
        .flat_map(|round| round.files.keys())
        .filter(|path| !current.files.contains_key(*path) && !is_prose(path))
        .collect();
    paths.into_iter().filter_map(move |path| {
        let round = deciding_round(usable, path)?;
        let seen = round.files.get(path)?;
        Some((path, round, seen))
    })
}

fn moved_evidence<'a>(exempt: &'a Exempt, base: &str) -> Option<&'a MovedBase> {
    exempt.moves.get(base)?.as_ref().ok()
}

fn changed_coverage(
    path: &str,
    digest: &str,
    round: Option<&ReviewRound>,
    current: &ChangeFingerprint,
    exempt: &Exempt,
) -> Coverage {
    let Some(round) =
        round.filter(|round| round.files.get(path).map(String::as_str) == Some(digest))
    else {
        return Coverage::Due(DueReason::Unreviewed);
    };
    if round.base == current.base {
        return Coverage::Covered { round: round.round };
    }
    match moved_evidence(exempt, &round.base) {
        Some(evidence) if evidence.between.contains(path) => {
            Coverage::Due(DueReason::TargetChanged)
        }
        Some(_) => Coverage::Covered { round: round.round },
        None => Coverage::Due(DueReason::Unreviewed),
    }
}

#[cfg(test)]
#[path = "coverage_tests.rs"]
mod tests;
