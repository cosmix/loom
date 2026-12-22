//! The words a dry-run finding says about one command's outcome.

use super::dry_run::{DryCommand, DryOutcome};
use crate::plan::schema::StageDefinition;

pub(super) fn describe(
    outcome: &DryOutcome,
    command: &DryCommand,
    has_dependencies: bool,
    covered: Option<&str>,
) -> String {
    match outcome {
        DryOutcome::Environment(marker) => {
            format!("hit an environment failure ({marker}) at the base commit")
        }
        DryOutcome::RefusedBind(note) => note.clone(),
        DryOutcome::Missing(marker) => {
            let start = format!("cannot start at the base commit ({marker})");
            match covered {
                Some(token) => {
                    format!("{start}; the stage's own files or artifacts cover `{token}`")
                }
                None if has_dependencies => format!("{start}; an earlier stage may provide it"),
                None => format!("{start} and the stage has no dependency that could provide it"),
            }
        }
        DryOutcome::TimedOut => format!(
            "timed out at the base commit after {}s, also on a second run in the same checkout",
            command.timeout.as_secs()
        ),
        DryOutcome::ZeroTests => {
            "selects zero tests at the base commit (expected when the plan adds them)".to_string()
        }
        DryOutcome::Passed => "already passes at the base commit".to_string(),
        DryOutcome::Failed => {
            "fails at the base commit (expected before the stage's work)".to_string()
        }
        DryOutcome::FailedTests(tail) => failed_tests_text(tail),
        DryOutcome::UnmetAssertions(unmet) => format!(
            "fails at the base commit though its test run exits 0: {unmet} (expected when the \
             stage's work adds what is missing)"
        ),
        DryOutcome::NotRun(error) => format!("could not run at the base commit: {error}"),
    }
}

/// The note for a test run that failed at the base commit: its failing tests
/// exist there, so the failure is the stage's stated work or a test broken
/// under this confinement. `tail` (the lines naming its failures, then the end of the
/// output) follows on indented lines, which the one-line collapsing of the command text never touches.
fn failed_tests_text(tail: &str) -> String {
    let mut text = "fails at the base commit: tests that already exist there fail under this \
                    confinement (expected only if fixing them is the stage's work)"
        .to_string();
    if !tail.is_empty() {
        text.push_str("; its failing lines and the end of its output:");
        for line in tail.lines() {
            text.push_str("\n    ");
            text.push_str(line);
        }
    }
    text
}

/// The word of `command` (a leading `./` stripped) that one of the stage's
/// `files:` globs or `artifacts:` paths names.
pub(super) fn covering_token(definition: &StageDefinition, command: &str) -> Option<String> {
    command
        .split_whitespace()
        .map(|word| word.strip_prefix("./").unwrap_or(word))
        .find(|token| {
            let artifact = definition.artifacts.iter().any(|path| path == token);
            artifact
                || definition
                    .files
                    .iter()
                    .any(|glob| glob::Pattern::new(glob).is_ok_and(|p| p.matches(token)))
        })
        .map(str::to_string)
}
