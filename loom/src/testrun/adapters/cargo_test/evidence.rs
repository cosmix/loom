//! Reads the tests a run shows passed.

use std::sync::LazyLock;

use regex::Regex;

use super::RUNNING;
use crate::testrun::recognize::{combined_output, pattern};
use crate::testrun::RunOutput;

/// `test <name> ... ok`; a `should_panic` test prints `<name> - should panic`.
static OK_LINE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^test (.+?)(?: - should panic(?: with .*)?)? \.\.\. ok\s*$"));

/// The names on `ok` lines, from every test binary of the output; `None` when
/// the output shows no `running N tests` line (a build failure, no output).
pub(super) fn passed_tests(out: &RunOutput<'_>) -> Option<Vec<String>> {
    let text = combined_output(out);
    if !RUNNING.is_match(&text) {
        return None;
    }
    Some(
        OK_LINE
            .captures_iter(&text)
            .map(|caps| caps[1].to_string())
            .collect(),
    )
}

#[cfg(test)]
#[path = "evidence_tests.rs"]
mod tests;
