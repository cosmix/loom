//! A failed impact selection as the gate records it: how it failed, whether
//! one failure is no worse than another, and how it is listed and bounded.
//!
//! A record lists at most `MAX_RECORDED_TESTS` names for display; what
//! identifies the whole selection is its digest
//! (`verify::impact_tests`' `selection_digest`).

use serde::{Deserialize, Serialize};

use crate::models::dispute::{
    strip_control, tail_to_byte_limit, truncate_to_byte_limit, FAILURE_OUTPUT_MAX_BYTES,
};

/// How a selection failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum FailureKind {
    /// Tests ran and some failed; `failed` is the count the runner reported.
    Fails {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        failed: Option<u64>,
    },
    /// The selection did not build.
    DoesNotBuild,
    /// The run ended non-zero, or by a signal, with output its adapter could
    /// not read.
    Unparsed {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        exit_code: Option<i32>,
    },
}

impl FailureKind {
    /// Whether `later` is provably no worse than `self`: both runs counted
    /// their failed tests, and `later` failed no more. Every other pair, an
    /// identical one included, proves nothing: a build failure, output the
    /// adapter could not read or a missing count says nothing about whether
    /// the same thing broke. Only the base comparison asks it, of two runs
    /// the same gate made; an accepted record must match exactly
    /// (`accepted`), since the observed report contains stage-controlled output.
    pub fn covers(&self, later: &FailureKind) -> bool {
        matches!(
            (self, later),
            (Self::Fails { failed: Some(known) }, Self::Fails { failed: Some(now) })
                if now <= known
        )
    }

    /// The failure as the gate phrases it: `fails (2 failed)`.
    pub fn describe(&self) -> String {
        match self {
            Self::Fails { failed: Some(n) } => format!("fails ({n} failed)"),
            Self::Fails { failed: None } => "fails".to_string(),
            Self::DoesNotBuild => "does not build".to_string(),
            Self::Unparsed { exit_code } => {
                let exit =
                    exit_code.map_or_else(|| "a signal".to_string(), |c| format!("exit {c}"));
                format!("ends with {exit} (output not parsed)")
            }
        }
    }
}

/// One failed impact selection, as the gate reports it, the observed record
/// keeps it (`observed`) and a dispute copies it from that record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImpactFailure {
    /// `IT-<runner>:<package>` (`failure_id`).
    pub id: String,
    /// The selection command, as the gate shows it.
    pub command: String,
    /// The selected tests: libtest paths, or files for a runner selecting by
    /// file.
    pub tests: Vec<String>,
    /// `selection_digest` of every selected test, whatever `tests` keeps.
    /// A record without one loads empty and matches no selection.
    #[serde(default)]
    pub selection_digest: String,
    pub kind: FailureKind,
    /// The tests the run's output names failed, at most `MAX_RECORDED_TESTS`;
    /// empty when its runner's output does not name them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failed_tests: Vec<String>,
    /// What the same selection did at the stage's base.
    pub base: String,
    /// How an earlier dispute accepted this selection's failure, when this
    /// run fails otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted: Option<String>,
    /// The end of the run's output, at most `FAILURE_OUTPUT_MAX_BYTES`.
    pub output: String,
}

impl ImpactFailure {
    /// The failure as the gate lists it: the failed tests when the output
    /// names them, else the selected ones followed by the end of the output,
    /// so a failure never needs its recorded output opened to be read.
    pub fn line(&self) -> String {
        let accepted = self
            .accepted
            .as_deref()
            .map(|why| format!("; {why}"))
            .unwrap_or_default();
        let tests = if self.failed_tests.is_empty() {
            listed(&self.tests)
        } else {
            named_failed(&self.failed_tests)
        };
        let excerpt = if self.failed_tests.is_empty() {
            output_excerpt(&self.output)
        } else {
            String::new()
        };
        format!(
            "{}: `{}` {} ({tests}); {}{accepted}{excerpt}",
            self.id,
            self.command,
            self.kind.describe(),
            self.base
        )
    }

    /// The failure with every field cut to its bound and stripped of control
    /// characters (the output keeps its line breaks and tabs): what loom
    /// records and a dispute carries. A selection of more than
    /// `MAX_RECORDED_TESTS` tests lists the first ones for display; the digest
    /// still identifies all of them.
    pub fn bounded(&self) -> Self {
        let text = |s: &str| truncate_to_byte_limit(&strip_control(s, &[]), MAX_TEXT_BYTES);
        let names = |tests: &[String]| -> Vec<String> {
            tests
                .iter()
                .take(MAX_RECORDED_TESTS)
                .map(|test| truncate_to_byte_limit(&strip_control(test, &[]), MAX_TEST_BYTES))
                .collect()
        };
        Self {
            id: truncate_to_byte_limit(&self.id, MAX_ID_BYTES),
            command: text(&self.command),
            tests: names(&self.tests),
            selection_digest: self.selection_digest.clone(),
            kind: self.kind.clone(),
            failed_tests: names(&self.failed_tests),
            base: text(&self.base),
            accepted: self.accepted.as_deref().map(text),
            output: tail_to_byte_limit(
                &strip_control(&self.output, &['\n', '\t']),
                FAILURE_OUTPUT_MAX_BYTES,
            ),
        }
    }
}

/// Most bytes of an id, a selected test's name, and the command, base and
/// accepted texts a recorded failure keeps.
pub(crate) const MAX_ID_BYTES: usize = 512;
const MAX_TEST_BYTES: usize = 512;
const MAX_TEXT_BYTES: usize = 1024;
/// Most selected test names a recorded failure lists for display.
const MAX_RECORDED_TESTS: usize = 64;

/// The most test names a failure lists.
const SELECTED_NAMES_SHOWN: usize = 10;

/// The selected tests, as a failure names them: the first `SELECTED_NAMES_SHOWN`.
pub(crate) fn listed(tests: &[String]) -> String {
    let shown = tests[..tests.len().min(SELECTED_NAMES_SHOWN)].join(", ");
    match tests.len().checked_sub(SELECTED_NAMES_SHOWN) {
        Some(more) if more > 0 => format!("selected: {shown}, and {more} more"),
        _ => format!("selected: {shown}"),
    }
}

/// The failed tests, as a failure names them: the first `SELECTED_NAMES_SHOWN`.
fn named_failed(tests: &[String]) -> String {
    let shown = tests[..tests.len().min(SELECTED_NAMES_SHOWN)].join(", ");
    match tests.len().checked_sub(SELECTED_NAMES_SHOWN) {
        Some(more) if more > 0 => format!("failed: {shown}, and {more} more"),
        _ => format!("failed: {shown}"),
    }
}

/// The most trailing output lines a failure whose output names no failed
/// test shows, and the most bytes of them.
const EXCERPT_LINES: usize = 15;
const EXCERPT_BYTES: usize = 1500;

/// The last non-blank lines of `output`, each indented under the failure, or
/// nothing when it printed none: the runner's own verdict and failures end
/// its output.
fn output_excerpt(output: &str) -> String {
    let tail = tail_to_byte_limit(output, EXCERPT_BYTES);
    let lines: Vec<&str> = tail
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    if lines.is_empty() {
        return String::new();
    }
    let kept = &lines[lines.len().saturating_sub(EXCERPT_LINES)..];
    format!("\n    output ends:\n      {}", kept.join("\n      "))
}

#[cfg(test)]
#[path = "impact_failure_tests.rs"]
mod tests;
