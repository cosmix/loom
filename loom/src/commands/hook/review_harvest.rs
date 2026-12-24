//! `loom hook review-harvest`: record a `loom-code-reviewer`'s final report as
//! a review round (DESIGN D12).
//!
//! `subagent-stop.sh` pipes `{stage_id, session_id, agent_id, transcript_path}`
//! here once it has validated the stop event. For a v2 stage this reads the
//! reviewer's report from the transcript tail, parses its last `loom-review`
//! block, and writes `reviews/<stage>/round-<n>.json` at the worktree's
//! reviewer-start change fingerprint; each suggestion becomes a `suggestion` entry in
//! the stage's memory journal. The report is read two ways, since a reviewer
//! may hand its report back through a tool call instead of ending its turn
//! with the report as plain text: the `message` input of the last
//! `SubagentHandback` tool call in an assistant entry, and the text of the
//! last assistant entry that has any. The hand-back is preferred; if both
//! parse and disagree, the hand-back wins and the round records why. A
//! missing or unreadable block still records the round, with `malformed` set
//! and no findings, and is one line on stderr. A harvest that records no round
//! for a v2 stage exits nonzero, and a known cause is one more stderr line,
//! `loom-review-harvest-cause=<token>`, so `subagent-stop.sh` can tell the
//! review gate why.
//!
//! One round is recorded per reviewer agent per reviewed state. A reviewer's
//! SubagentStop can fire twice (the lifecycle journal shows two stops for one
//! agent id seconds apart, the second with a longer transcript), so a harvest
//! first loads the immutable start snapshot, then looks for a recorded round
//! with the same agent id, start fingerprint
//! and parsed review: the same findings (their ids aside), `resolved` and
//! `unresolved`, or both malformed. Finding one, it writes and journals
//! nothing and succeeds, even if the worktree has changed since. Suggestions are
//! not stored in the round and are not compared. The check, the round number and
//! the write share the store's review lock, so two concurrent harvests of one
//! report record it once. A different report, or from the same start snapshot,
//! is a new round. An edit since the start snapshot refuses any new round and
//! requires a new reviewer invocation. A report with a `scope` is refused only
//! when a scope file or the base changed; it is recorded as a scoped round.
//!
//! Suggestions are journaled before the round is written, because the round
//! is immutable and may only name entries that exist. If `write_round` then
//! fails, those entries stay pending in the journal with no round naming them.

use std::io::{self, Read};
use std::path::{Path, PathBuf};

use anyhow::{ensure, Context, Result};
use chrono::Utc;
use serde::de::DeserializeOwned;
use serde::Deserialize;

use crate::commands::hook::review_start::{self, ReviewInvocation};
use crate::commands::hook::review_transcript::reviewer_review;
use crate::fs::memory::{
    append_entry, validate_content, validate_evidence, MemoryEntry, MemoryEntryType,
};
use crate::fs::stage_store::load_stage;
use crate::fs::work_dir::WorkDir;
use crate::git::get_worktree_path;
use crate::models::dispute::truncate_to_byte_limit;
use crate::models::stage::Stage;
use crate::utils::text::single_line;
use crate::validation::validate_id;
use crate::verify::review::fingerprint::{self, ChangeFingerprint};
use crate::verify::review::report::{ParsedReview, Suggestion};
use crate::verify::review::store::{
    self, RecordedFinding, ReviewRound, RoundDecision, RECORD_VERSION,
};

#[path = "review_harvest_failure.rs"]
mod failure;
use failure::{failure_cause, HarvestFailure, CAUSE_PREFIX};

#[path = "review_harvest_scope.rs"]
mod scope;
#[path = "review_harvest_sweep.rs"]
mod sweep;
pub use sweep::review_sweep;
pub(crate) use sweep::sweep_handed_back_reviewers;

const MAX_INPUT_BYTES: u64 = 64 * 1024;
/// `validate_content`'s limit on a memory entry.
const MAX_ENTRY_BYTES: usize = 2000;

/// The stop event `subagent-stop.sh` pipes in.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HarvestInput {
    pub stage_id: String,
    /// The parent Claude session; its `subagents/` directory holds the transcript.
    pub session_id: String,
    pub agent_id: String,
    pub transcript_path: PathBuf,
}

impl HarvestInput {
    /// The invocation whose start evidence this stop must match.
    pub(super) fn invocation(&self) -> ReviewInvocation {
        ReviewInvocation {
            stage_id: self.stage_id.clone(),
            session_id: self.session_id.clone(),
            agent_id: self.agent_id.clone(),
        }
    }
}

/// What one harvest did.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Harvest {
    /// Not a v2 stage: nothing is written.
    Skipped,
    /// Round `round` is written; `malformed` says why its block was unreadable,
    /// `unjournaled` why some of its suggestions are not in the journal, and
    /// `discrepancy` why the hand-back and final text disagreed when both
    /// parsed.
    Recorded {
        round: u32,
        malformed: Option<String>,
        unjournaled: Option<String>,
        discrepancy: Option<String>,
    },
    /// Round `round` already records this agent's report at this fingerprint:
    /// nothing is written or journaled.
    Duplicate { round: u32 },
}

/// `loom hook review-harvest`: reads the stop event on stdin, `LOOM_WORK_DIR`
/// from the environment. An error is the nonzero exit `subagent-stop.sh` turns
/// into a stop-skips row.
pub fn review_harvest() -> Result<()> {
    let input: HarvestInput = read_input()?;
    let outcome = harvest(&work_dir_from_env()?, &input).inspect_err(|error| {
        if let Some(cause) = failure_cause(error) {
            eprintln!("{CAUSE_PREFIX}{cause}");
        }
    })?;
    match outcome {
        Harvest::Recorded {
            round,
            malformed,
            unjournaled,
            discrepancy,
        } => {
            if let Some(reason) = malformed {
                eprintln!(
                    "loom hook review-harvest: review round {round} is malformed: {}",
                    single_line(&reason)
                );
            }
            if let Some(reason) = unjournaled {
                eprintln!(
                    "loom hook review-harvest: review round {round}: {}",
                    single_line(&reason)
                );
            }
            if let Some(reason) = discrepancy {
                eprintln!(
                    "loom hook review-harvest: review round {round}: {}",
                    single_line(&reason)
                );
            }
        }
        Harvest::Duplicate { round } => eprintln!(
            "loom hook review-harvest: this report is already recorded as review round {round}"
        ),
        Harvest::Skipped => {}
    }
    Ok(())
}

/// Record the reviewer's report for `input.stage_id` in `work_dir`.
pub(crate) fn harvest(work_dir: &Path, input: &HarvestInput) -> Result<Harvest> {
    validate_id(&input.stage_id).context("invalid stage id")?;
    let stage = load_stage(&input.stage_id, work_dir)?;
    if stage.plan_version != 2 {
        return Ok(Harvest::Skipped);
    }
    let (parsed, discrepancy) =
        reviewer_review(input).context(HarvestFailure::TranscriptUnusable)?;
    let reviewed = review_start::load(work_dir, &input.invocation())
        .context(HarvestFailure::NoStartEvidence)?;
    let parsed = scope::validate(parsed, &reviewed);
    let worktree = stage_worktree(work_dir, &stage)?;
    let target = crate::fs::resolve_target_branch_from_config(work_dir, &worktree)?;
    let current = fingerprint::compute(&worktree, &target)?;
    let mut unjournaled = None;
    let decision = store::record_round(work_dir, &stage.id, |number, recorded| {
        let repeats = |round: &&ReviewRound| {
            records_same_review(round, &input.agent_id, &reviewed.value, &parsed)
        };
        // A repeat stop is checked first: edits made since the recorded round
        // are that round's staleness to report, and this stop writes nothing.
        if let Some(existing) = recorded.iter().find(repeats) {
            return Ok(RoundDecision::Duplicate(existing.round));
        }
        if !scope::intact(&parsed, &reviewed, &current) {
            return Err(HarvestFailure::WorktreeChanged.into());
        }
        let (mut round, suggestions) = build_round(number, &input.agent_id, reviewed, parsed)?;
        // Journal first: the round is immutable once written, so it may only
        // name the suggestion entries that exist.
        let (journaled, missing) = journal_suggestions(work_dir, &stage.id, &suggestions);
        round.suggestion_memory_ids = journaled;
        unjournaled = missing;
        Ok(RoundDecision::Record(Box::new(round)))
    })?;
    Ok(match decision {
        RoundDecision::Duplicate(round) => Harvest::Duplicate { round },
        RoundDecision::Record(round) => Harvest::Recorded {
            round: round.round,
            malformed: round.malformed,
            unjournaled,
            discrepancy,
        },
    })
}

/// Whether `round` already records `agent_id`'s `parsed` report at
/// `fingerprint`: ids, timestamps and round numbers are not compared, and two
/// malformed reports match whatever their reasons.
fn records_same_review(
    round: &ReviewRound,
    agent_id: &str,
    fingerprint: &str,
    parsed: &Result<ParsedReview, String>,
) -> bool {
    if round.agent_id != agent_id || round.fingerprint != fingerprint {
        return false;
    }
    match parsed {
        Err(_) => round.malformed.is_some(),
        Ok(review) => {
            round.malformed.is_none()
                && round.scope == review.scope
                && round.dropped_scope == review.dropped_scope
                && round.resolved == review.resolved
                && round.unresolved == review.unresolved
                && round
                    .findings
                    .iter()
                    .map(|recorded| &recorded.finding)
                    .eq(&review.findings)
        }
    }
}

/// Append `entries` to the stage's journal in order, stopping at the first
/// failure. Returns the ids appended and, on a failure, why the rest are not.
fn journal_suggestions(
    work_dir: &Path,
    stage_id: &str,
    entries: &[MemoryEntry],
) -> (Vec<String>, Option<String>) {
    let mut ids = Vec::new();
    for entry in entries {
        if let Err(error) = append_entry(work_dir, stage_id, entry) {
            let reason = format!(
                "journaled {} of {} suggestions: {error:#}",
                ids.len(),
                entries.len()
            );
            return (ids, Some(reason));
        }
        ids.push(entry.id.clone());
    }
    (ids, None)
}

pub(super) fn read_input<T: DeserializeOwned>() -> Result<T> {
    let mut input = String::new();
    io::stdin()
        .take(MAX_INPUT_BYTES + 1)
        .read_to_string(&mut input)
        .context("reading the stop event")?;
    ensure!(
        input.len() as u64 <= MAX_INPUT_BYTES,
        "the stop event is too large"
    );
    serde_json::from_str(&input).context("parsing the stop event")
}

pub(super) fn work_dir_from_env() -> Result<PathBuf> {
    let work_dir = std::env::var_os("LOOM_WORK_DIR").context("LOOM_WORK_DIR is unset")?;
    let work_dir = PathBuf::from(work_dir);
    ensure!(work_dir.is_dir(), "LOOM_WORK_DIR is not a directory");
    // A stage session reaches the state directory through its worktree's
    // symlink, and the project root derives from this path.
    work_dir.canonicalize().context("resolving LOOM_WORK_DIR")
}

/// The round for `parsed`, and the suggestion entries to journal for it.
fn build_round(
    number: u32,
    agent_id: &str,
    current: ChangeFingerprint,
    parsed: Result<ParsedReview, String>,
) -> Result<(ReviewRound, Vec<MemoryEntry>)> {
    let mut round = ReviewRound {
        version: RECORD_VERSION,
        round: number,
        agent_id: agent_id.to_string(),
        harvested_at: Utc::now(),
        fingerprint: current.value,
        base: current.base,
        files: current.files,
        malformed: None,
        scope: None,
        findings: Vec::new(),
        resolved: Vec::new(),
        unresolved: Vec::new(),
        suggestion_memory_ids: Vec::new(),
        dropped_scope: Vec::new(),
    };
    let review = match parsed {
        Ok(review) => review,
        Err(reason) => {
            round.malformed = Some(reason);
            return Ok((round, Vec::new()));
        }
    };
    round.findings = (1..)
        .zip(review.findings)
        .map(|(k, finding)| RecordedFinding {
            id: store::finding_id(number, k),
            finding,
        })
        .collect();
    let mut entries = Vec::new();
    for suggestion in &review.suggestions {
        // Never fails: content is non-empty and clipped to MAX_ENTRY_BYTES, evidence is a fixed
        // `review round <n>`. Keep both inside the memory validators or the round goes unwritten.
        entries.extend(suggestion_entry(suggestion, number)?);
    }
    round.scope = review.scope;
    round.dropped_scope = review.dropped_scope;
    round.resolved = review.resolved;
    round.unresolved = review.unresolved;
    Ok((round, entries))
}

/// A `suggestion` entry `<file>:<line> <text>`; none for a suggestion without text.
fn suggestion_entry(suggestion: &Suggestion, round: u32) -> Result<Option<MemoryEntry>> {
    let text = single_line(&suggestion.text);
    if text.is_empty() {
        return Ok(None);
    }
    let file = suggestion
        .file
        .as_deref()
        .map(single_line)
        .unwrap_or_default();
    let content = match (file.is_empty(), suggestion.line) {
        (true, _) => text,
        (false, Some(line)) => format!("{file}:{line} {text}"),
        (false, None) => format!("{file} {text}"),
    };
    let entry = MemoryEntry::new(
        MemoryEntryType::Suggestion,
        truncate_to_byte_limit(&content, MAX_ENTRY_BYTES),
    )
    .with_evidence(vec![format!("review round {round}")]);
    validate_content(&entry.content)?;
    validate_evidence(&entry.evidence)?;
    Ok(Some(entry))
}

/// The stage's worktree in the project that holds `work_dir`.
pub(super) fn stage_worktree(work_dir: &Path, stage: &Stage) -> Result<PathBuf> {
    let id = stage
        .worktree
        .as_deref()
        .with_context(|| format!("stage '{}' has no worktree", stage.id))?;
    validate_id(id).context("invalid worktree id")?;
    let state = WorkDir::new(work_dir)?;
    let project = state
        .project_root()
        .context("the state directory has no project root")?;
    let worktree = get_worktree_path(id, project);
    ensure!(
        worktree.is_dir(),
        "the worktree {} does not exist",
        worktree.display()
    );
    Ok(worktree)
}

#[cfg(test)]
#[path = "review_harvest_tests.rs"]
mod tests;
