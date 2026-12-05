//! The review gate at stage completion (DESIGN D12).
//!
//! A v2 `standard` or `integration-verify` stage completes only when a
//! well-formed review round of the whole change (no `scope`) is recorded, the
//! latest such round covers the worktree's current changes, and no finding,
//! own or carried, is open.

use anyhow::{bail, Context, Result};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

use super::base_move;
use super::fingerprint::{self, ChangeFingerprint};
use super::frozen_cover::{frozen_digests, only_intact_frozen};
use super::store::{self, ReviewRound};
use crate::fs::safe_read::read_to_string_no_follow;
use crate::models::review::OpenFinding;
use crate::models::stage::{Stage, StageType};
use crate::utils::text::single_line;

/// Whether the review gate and the test-integrity gate cover `stage`: a v2
/// `standard` or `integration-verify` stage.
pub fn covers(stage: &Stage) -> bool {
    stage.plan_version == 2
        && matches!(
            stage.stage_type,
            StageType::Standard | StageType::IntegrationVerify
        )
}

/// [`check`] against the worktree's fingerprint from the loom daemon that
/// owns it ([`fingerprint::compute`]), for a stage the gate [`covers`]; any
/// other stage passes. A stage the gate covers must have a worktree.
pub fn check_at_completion(
    stage: &Stage,
    work_dir: &Path,
    worktree_root: Option<&Path>,
    target_branch: &str,
) -> Result<()> {
    if !covers(stage) {
        return Ok(());
    }
    let Some(worktree_root) = worktree_root else {
        bail!(
            "Stage '{}': no worktree to check the review against",
            stage.id
        );
    };
    let current = fingerprint::compute(worktree_root, target_branch)
        .context("failed to compute the worktree's change fingerprint for the review gate")?;
    check(stage, work_dir, &current)
}

/// Fail, listing every problem at once, unless the latest well-formed unscoped
/// review round covers the `current` changes and no finding is open. `current`
/// must come from the same observer as the rounds' fingerprints: the daemon.
pub fn check(stage: &Stage, work_dir: &Path, current: &ChangeFingerprint) -> Result<()> {
    let rounds = store::load_rounds(work_dir, &stage.id)?;
    let rulings = store::load_rulings(work_dir, &stage.id)?;
    let carried = store::load_carried(work_dir, &stage.id)?;
    let mut problems = Vec::new();
    match rounds.iter().rev().find(|round| round.counts_for_gate()) {
        None => problems.push(no_gate_round(&rounds)),
        Some(latest) => problems.extend(stale_review(stage, work_dir, latest, current)),
    }
    let open = store::open_among(&rounds, &rulings, &carried);
    problems.extend(open.iter().map(describe_open));
    if problems.is_empty() {
        return Ok(());
    }
    let mut message = failure_message(&stage.id, &problems, !open.is_empty(), rounds.last());
    if let Some(hint) = harvest_hint(work_dir, &stage.id, rounds.len()) {
        message.push('\n');
        message.push_str(&hint);
    }
    bail!("{message}")
}

/// The problem when no recorded round counts, saying why scoped ones do not.
fn no_gate_round(rounds: &[ReviewRound]) -> String {
    let mut problem = "no well-formed review round is recorded".to_string();
    let scoped = rounds
        .iter()
        .filter(|round| round.is_well_formed() && round.is_scoped())
        .count();
    if scoped > 0 {
        problem.push_str(&format!(
            " ({scoped} scoped round(s) do not count: a scoped round covers part of the change)"
        ));
    }
    problem
}

/// The agent type whose spawns and skipped stops the hint counts.
pub(crate) const REVIEWER_AGENT_TYPE: &str = "loom-code-reviewer";
/// Ledger files a session can write are read up to this many bytes.
const MAX_LEDGER_BYTES: u64 = 1024 * 1024;
/// Skipped-stop lines the hint prints (the latest ones).
const MAX_SKIP_LINES: usize = 5;
/// Characters of a ledger `agent_id` or `reason` the hint prints.
const MAX_FIELD_CHARS: usize = 64;

/// Why a reviewer stop may not have produced a round: when the stage's hook
/// ledgers show more `loom-code-reviewer` spawns than recorded `rounds`, the
/// count of unharvested stops and the reasons the SubagentStop hook logged
/// for skipping them. `None` when every spawn has a round or the ledgers are
/// unreadable; advisory text, so it never fails.
pub fn harvest_hint(work_dir: &Path, stage_id: &str, rounds: usize) -> Option<String> {
    let dir = work_dir.join("subagents").join(stage_id);
    let spawns: BTreeSet<String> = reviewer_rows(&dir.join("starts.jsonl"))
        .iter()
        .filter_map(|row| Some(row.get("agent_id")?.as_str()?.to_owned()))
        .collect();
    let unharvested = spawns.len().checked_sub(rounds).filter(|k| *k > 0)?;
    let skips = reviewer_rows(&dir.join("stop-skips.jsonl"));
    let latest = skips.len().saturating_sub(MAX_SKIP_LINES);
    let mut hint = format!(
        "Reviewer stop events: {} reviewer spawns, {rounds} rounds, \
         {unharvested} stop events not harvested.",
        spawns.len()
    );
    for row in &skips[latest..] {
        let field = |name| ledger_text(row.get(name).and_then(Value::as_str).unwrap_or(""));
        hint.push_str(&format!(
            "\n  skipped stop: agent {}: {}",
            field("agent_id"),
            field("reason")
        ));
    }
    hint.push_str(
        "\nRun the review again with LOOM_HOOK_DEBUG=1 to see why the SubagentStop hook \
         skipped a stop.",
    );
    Some(hint)
}

/// The parsable rows of a JSONL ledger whose `agent_type` is the reviewer.
/// A symlink, a non-file, an oversized file and an unparsable line yield
/// nothing: a session can write these files.
fn reviewer_rows(path: &Path) -> Vec<Value> {
    let Some(text) = read_ledger(path) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|row| row.get("agent_type").and_then(Value::as_str) == Some(REVIEWER_AGENT_TYPE))
        .collect()
}

fn read_ledger(path: &Path) -> Option<String> {
    read_to_string_no_follow(path, MAX_LEDGER_BYTES).ok()
}

/// `text` reduced to `[A-Za-z0-9_.-]`, at most [`MAX_FIELD_CHARS`] characters.
fn ledger_text(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
        .take(MAX_FIELD_CHARS)
        .collect()
}

/// Why `latest` no longer covers the `current` changes. On the same base,
/// accepted frozen replacements preserve coverage. After a merge-base move,
/// `base_move` must prove the stage changes are the reviewed ones.
fn stale_review(
    stage: &Stage,
    work_dir: &Path,
    latest: &ReviewRound,
    current: &ChangeFingerprint,
) -> Option<String> {
    if covers_review(latest, current) {
        return None;
    }
    let since = if base_move::moved(latest, current) {
        let moved = format!(
            "the base commit moved from {} to {}",
            single_line(&latest.base),
            single_line(&current.base)
        );
        match base_move::unproven_for_stage(stage, work_dir, latest, current) {
            Ok(unproven) if unproven.is_empty() => return None,
            Ok(unproven) => format!("{moved}; {}", unproven.describe()),
            Err(error) => format!(
                "{moved} and the bases could not be compared: {}",
                single_line(&format!("{error:#}"))
            ),
        }
    } else {
        let changed = fingerprint::changed_since(&latest.files, &current.files);
        if latest.base == current.base
            && !changed.is_empty()
            && frozen_digests(stage, work_dir)
                .is_some_and(|frozen| only_intact_frozen(&changed, &current.files, &frozen))
        {
            return None;
        }
        same_base_changes(&changed)
    };
    Some(format!(
        "review round {} saw {}, but the worktree is now at {} ({since})",
        latest.round, latest.fingerprint, current.value
    ))
}

/// Whether `latest` covers the `current` changes as the gate judges it, a
/// merge-base move or accepted frozen replacement included.
pub fn round_covers(
    stage: &Stage,
    work_dir: &Path,
    latest: &ReviewRound,
    current: &ChangeFingerprint,
) -> bool {
    stale_review(stage, work_dir, latest, current).is_none()
}

/// The paths whose digests differ from what `latest` saw, or the base change.
fn same_base_changes(changed: &[String]) -> String {
    if changed.is_empty() {
        "the base commit changed".to_string()
    } else {
        let paths: Vec<String> = changed.iter().map(|path| single_line(path)).collect();
        format!("changed since: {}", paths.join(", "))
    }
}

/// Whether a round covers the current tree, allowing unprotected prose changes.
pub fn covers_review(latest: &ReviewRound, current: &ChangeFingerprint) -> bool {
    latest.fingerprint == current.value
        || (!latest.base.is_empty()
            && latest.base == current.base
            && !latest.behaviour.is_empty()
            && !current.behaviour.is_empty()
            && latest.behaviour == current.behaviour)
}

fn describe_open(open: &OpenFinding) -> String {
    let finding = &open.finding;
    format!(
        "open finding {} ({}) {}:{}: {}",
        open.id,
        single_line(&finding.severity),
        single_line(&finding.file),
        finding.line,
        single_line(&finding.claim)
    )
}

fn failure_message(
    stage_id: &str,
    problems: &[String],
    has_open: bool,
    last_round: Option<&ReviewRound>,
) -> String {
    let mut message = format!(
        "review gate failed for stage '{stage_id}':\n  - {}",
        problems.join("\n  - ")
    );
    let malformed = last_round.and_then(|round| Some((round.round, round.malformed.as_ref()?)));
    if let Some((round, reason)) = malformed {
        message.push_str(&format!(
            "\nThe latest review round ({round}) is malformed: {:?}",
            single_line(reason)
        ));
    }
    if has_open {
        message.push_str(&format!(
            "\nOpen findings: fix them and run a re-review, or dispute them together with \
             `loom stage dispute-findings {stage_id} --finding <id> ... --reason ...`."
        ));
    }
    message.push_str(&format!(
        "\nRun `loom stage review status {stage_id}` for the rounds, the open findings and \
         the files changed since the latest review."
    ));
    message
}

#[cfg(test)]
mod test_support {
    use super::*;
    use crate::models::review::Finding;
    use crate::verify::review::store::{finding_id, RecordedFinding, RECORD_VERSION};

    fn finding(claim: &str) -> Finding {
        Finding {
            severity: "major".to_string(),
            file: "src/a.rs".to_string(),
            line: 42,
            claim: claim.to_string(),
            scenario: Some("empty input → panic".to_string()),
            rule: None,
        }
    }

    pub(super) fn round(
        number: u32,
        at: &ChangeFingerprint,
        claims: &[&str],
        resolved: &[&str],
    ) -> ReviewRound {
        let findings = claims
            .iter()
            .enumerate()
            .map(|(index, claim)| RecordedFinding {
                id: finding_id(number, index + 1),
                finding: finding(claim),
            });
        ReviewRound {
            version: RECORD_VERSION,
            round: number,
            agent_id: format!("agent-{number}"),
            harvested_at: chrono::Utc::now(),
            fingerprint: at.value.clone(),
            base: at.base.clone(),
            behaviour: at.behaviour.clone(),
            files: at.files.clone(),
            malformed: None,
            scope: None,
            findings: findings.collect(),
            resolved: resolved.iter().map(|id| id.to_string()).collect(),
            unresolved: Vec::new(),
            suggestion_memory_ids: Vec::new(),
        }
    }
}

#[cfg(test)]
#[path = "gate_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "gate_base_move_tests.rs"]
mod base_move_tests;

#[cfg(test)]
#[path = "gate_hint_tests.rs"]
mod hint_tests;
