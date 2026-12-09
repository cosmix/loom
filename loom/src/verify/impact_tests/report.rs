//! Judging the selections that failed (DESIGN D14, D15). A failure identical
//! to one a dispute of the stage accepted is a note; one that fails at the
//! stage's base no better is a pre-existing failure and a note. The rest fail
//! the gate, which names each by its id and gives the dispute command that
//! contests the ones loom keeps for a dispute.

use anyhow::Result;
use std::collections::BTreeSet;
use std::fmt;

use super::accepted::{AcceptedImpact, Standing};
use super::base::{compare, BaseProbe};
use super::observed::MAX_OBSERVED_FAILURES;
use super::runs::{Failed, Selection};
use super::{ImpactOutcome, FULL_SUITE};
use crate::models::impact::ImpactFailure;
use crate::testrun::command::shell_word;

/// A completion check's selections, judged.
pub(super) struct Report {
    pub(super) outcome: ImpactOutcome,
    /// The failures the stage fixes or disputes.
    pub(super) failures: Vec<ImpactFailure>,
    /// A loopback opt-in note for a failure, as (failure id, note): shown
    /// beside the failure's line, not in its output excerpt.
    pub(super) hints: Vec<(String, String)>,
}

/// The (id, note) of each of `failed` whose run printed a refused bind.
fn bind_notes(failed: &[Failed]) -> Vec<(String, String)> {
    failed
        .iter()
        .filter_map(|f| Some((f.id.clone(), f.failure.note.clone()?)))
        .collect()
}

/// `noted` cut to the failures `failures` kept, the first note per id.
fn kept_hints(noted: Vec<(String, String)>, failures: &[ImpactFailure]) -> Vec<(String, String)> {
    let mut kept: Vec<(String, String)> = Vec::new();
    for (id, note) in noted {
        let standing = failures.iter().any(|failure| failure.id == id);
        if standing && !kept.iter().any(|(seen, _)| *seen == id) {
            kept.push((id, note));
        }
    }
    kept
}

impl Selection<'_> {
    fn vouched(&self) -> Option<BTreeSet<String>> {
        if !self.complete || self.ran.is_empty() || !self.failed.is_empty() {
            return None;
        }
        let mut vouched = BTreeSet::new();
        for (path, ids) in &self.candidates {
            // A test file's witnesses are its own functions: a group that passed
            // on other tests says nothing of them, so each is witnessed only by
            // an `ok` line carrying its name.
            let witnessed = ids
                .iter()
                .filter_map(|id| self.names.get(id))
                .any(|target| {
                    target
                        .name
                        .as_ref()
                        .is_some_and(|name| self.passed.contains(name))
                });
            if witnessed {
                vouched.insert(path.clone());
            }
        }
        Some(vouched)
    }
}

impl Report {
    /// Judge what `selection` left against `accepted`, then at `base`.
    pub(super) fn judge(
        selection: Selection<'_>,
        accepted: &AcceptedImpact,
        base: &BaseProbe<'_>,
    ) -> Self {
        let vouched = selection.vouched();
        let Selection {
            ran,
            mut notes,
            failed,
            ..
        } = selection;
        let mut unsettled = Vec::new();
        for mut failed in failed {
            match accepted.standing(&failed.id, &failed.failure.kind, &failed.targets) {
                Standing::Covered(note) => {
                    notes.insert(format!("{note}; {FULL_SUITE}"));
                }
                Standing::Changed(why) => {
                    failed.accepted = Some(why);
                    unsettled.push(failed);
                }
                Standing::Unaccepted => unsettled.push(failed),
            }
        }
        let noted = bind_notes(&unsettled);
        let failures = compare(base, unsettled, &mut notes);
        let hints = kept_hints(noted, &failures);
        Self {
            outcome: ImpactOutcome {
                vouched,
                ran,
                notes: notes.into_iter().collect(),
            },
            failures,
            hints,
        }
    }

    /// The outcome, or an [`ImpactTestsFailed`] listing every failure and the
    /// dispute that contests them.
    pub(super) fn into_outcome(self, stage_id: &str) -> Result<ImpactOutcome> {
        if self.failures.is_empty() {
            return Ok(self.outcome);
        }
        Err(ImpactTestsFailed {
            message: failure_message(stage_id, &self.failures, &self.hints),
            failures: self.failures,
        }
        .into())
    }
}

/// The error [`super::run`] fails with when selections fail: the gate's
/// message, and the failures loom records for a dispute to name
/// (`observed`). A caller finds it with `anyhow::Error::downcast_ref`.
#[derive(Debug)]
pub struct ImpactTestsFailed {
    message: String,
    pub failures: Vec<ImpactFailure>,
}

impl fmt::Display for ImpactTestsFailed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ImpactTestsFailed {}

#[cfg(test)]
impl ImpactTestsFailed {
    /// The error `into_outcome` builds, for a test of a caller that downcasts it.
    pub(crate) fn for_test(stage_id: &str, failures: Vec<ImpactFailure>) -> Self {
        Self {
            message: failure_message(stage_id, &failures, &[]),
            failures,
        }
    }
}

/// The gate's message: each failure's line, then its hint in `hints`, if any.
fn failure_message(
    stage_id: &str,
    failures: &[ImpactFailure],
    hints: &[(String, String)],
) -> String {
    let lines: Vec<String> = failures
        .iter()
        .map(
            |failure| match hints.iter().find(|(id, _)| *id == failure.id) {
                Some((_, note)) => format!("{}\n    {note}", failure.line()),
                None => failure.line(),
            },
        )
        .collect();
    let (kept, beyond) = failures.split_at(failures.len().min(MAX_OBSERVED_FAILURES));
    let tests: Vec<String> = kept
        .iter()
        .map(|failure| format!("--test {}", shell_word(&failure.id)))
        .collect();
    format!(
        "impact-selected tests failed for stage '{stage_id}':\n  - {}\n\
         These tests reach code the stage changed: fix the regression, then complete the stage \
         again. A failure this stage did not cause (its diff cannot reach the cause, or the base \
         could not be compared) is disputed, never blocked:\n  \
         loom stage dispute-criteria {stage_id} --field impact-tests {} --reason \"<why this \
         stage did not cause it>\"{}",
        lines.join("\n  - "),
        tests.join(" "),
        beyond_note(beyond)
    )
}

/// What the message says of the failures past the `MAX_OBSERVED_FAILURES`
/// loom keeps for a dispute: none of them can be disputed after this run.
fn beyond_note(beyond: &[ImpactFailure]) -> String {
    if beyond.is_empty() {
        return String::new();
    }
    let ids: Vec<&str> = beyond.iter().map(|failure| failure.id.as_str()).collect();
    format!(
        "\nLoom keeps the first {MAX_OBSERVED_FAILURES} failures for a dispute, so {} cannot be \
         disputed after this run: fix them, or fix or dispute the first ones and complete the \
         stage again.",
        ids.join(", ")
    )
}

#[cfg(test)]
#[path = "report_digest_tests.rs"]
mod digest_tests;
#[cfg(test)]
#[path = "report_tests.rs"]
mod tests;
