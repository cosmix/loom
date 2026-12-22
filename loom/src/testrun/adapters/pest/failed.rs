//! Unproven: written from the documented format
//! The failed tests of a Pest run (default printer) and the narrowing of its command with `--filter`.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

use crate::testrun::command::regex_literal;
use crate::testrun::recognize::{combined_output, has_flag, pattern};
use crate::testrun::{RunOutput, RunSummary};

static FAILED_HEADING: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^[ \t]+FAILED[ \t]+(\S.*?)\s*$"));
/// The exception class a heading may carry, right-aligned after spaces.
static EXCEPTION_CLASS: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"[ \t]{2,}(?:[A-Za-z_][A-Za-z0-9_]*\\)*[A-Z][A-Za-z0-9_]*$"));
/// Categories of the `Tests:` line that leave a test unrun or can fail the run
/// under `--fail-on-*`.
static NOT_CLEAN: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?m)^[ \t]*Tests:[^\r\n]*\b[1-9]\d*[ \t]+(?:skipped|incomplete|risky|warnings?|notices?|deprecat(?:ed|ions?))\b",
    )
});
static CLASS_NAME: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^[A-Za-z_][A-Za-z0-9_]*(\\[A-Za-z_][A-Za-z0-9_]*)*$"));
static TITLE_TEXT: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[A-Za-z0-9]+( [A-Za-z0-9]+)*$"));

/// The distinct failed test names from Pest's default failure headings,
/// confirmed against `summary.failed`.
pub(super) fn failed_tests(out: &RunOutput<'_>, summary: &RunSummary) -> Option<Vec<String>> {
    if summary.build_failed {
        return None;
    }
    let text = combined_output(out);
    let mut seen = HashSet::new();
    let mut names = Vec::new();
    for captures in FAILED_HEADING.captures_iter(&text) {
        let name = EXCEPTION_CLASS.replace(&captures[1], "").into_owned();
        // A run of spaces left over is a column this reading does not know.
        if name.contains("  ") {
            return None;
        }
        if seen.insert(name.clone()) {
            names.push(name);
        }
    }
    if names.is_empty() || summary.failed != Some(names.len() as u64) {
        return None;
    }
    Some(names)
}

/// Whether the summary shows that every test ran and none was flagged.
pub(super) fn summary_is_clean(out: &RunOutput<'_>) -> bool {
    !NOT_CLEAN.is_match(&combined_output(out))
}

/// Narrow a Pest invocation to `failed` with `--filter`, preserving its
/// launcher and remaining arguments.
pub(super) fn failed_only_argv(argv: &[String], failed: &[String]) -> Option<Vec<String>> {
    if failed.is_empty() {
        return None;
    }
    let args = super::pest_args(argv)?;
    if has_existing_selection_or_early_stop(&args) {
        return None;
    }
    let pattern = filter_pattern(failed)?;
    let head = &argv[..argv.len() - args.len()];
    let mut narrowed = Vec::with_capacity(head.len() + 2 + args.len());
    narrowed.extend(head.iter().cloned());
    narrowed.push("--filter".to_string());
    narrowed.push(pattern);
    narrowed.extend(args);
    Some(narrowed)
}

fn has_existing_selection_or_early_stop(args: &[String]) -> bool {
    super::FILTER_FLAGS.iter().any(|flag| has_flag(args, flag))
        || has_flag(args, "--bail")
        || has_flag(args, "--retry")
        || args.iter().any(|word| word.starts_with("--stop-on"))
}

fn filter_pattern(failed: &[String]) -> Option<String> {
    let mut seen = HashSet::new();
    let mut alternatives = Vec::with_capacity(failed.len());
    for name in failed {
        let (class, title) = name.split_once(" > ")?;
        if title.contains(" > ") || !CLASS_NAME.is_match(class) || !TITLE_TEXT.is_match(title) {
            return None;
        }
        let term = format!("{}::{}", regex_literal(class), regex_literal(title));
        if seen.insert(term.clone()) {
            alternatives.push(term);
        }
    }
    Some(format!(r"~\A(?:{})\z~", alternatives.join("|")))
}

#[cfg(test)]
#[path = "failed_tests.rs"]
mod tests;
