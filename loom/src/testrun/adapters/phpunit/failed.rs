//! Unproven: written from the documented format
//! The failed tests of a PHPUnit run (text result printer) and the narrowing of its command with `--filter`.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

use crate::testrun::command::regex_literal;
use crate::testrun::recognize::{combined_output, has_flag, pattern};
use crate::testrun::{RunOutput, RunSummary};

static COUNTED_SECTION: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^There (?:was|were) \d+ (?:failure|failures|error|errors):\s*$"));
static OTHER_SECTION: LazyLock<Regex> = LazyLock::new(|| pattern(r"^There (?:was|were) \d+ "));
static SUMMARY_START: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^(?:FAILURES!|ERRORS!|WARNINGS!|OK)"));
static NUMBERED_ITEM: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(\d+)\) (.+?)\s*$"));
static TEST_ITEM: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[A-Za-z_\\][\w\\]*::\w"));

/// Categories of the `Tests:` line that leave a test unrun or can fail the run
/// under `--fail-on-*`.
static NOT_CLEAN: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?m)^Tests:[^\r\n]*\b(?:Skipped|Incomplete|Risky|Warnings|Notices|Deprecations):[ \t]*[1-9]",
    )
});

/// Whether the summary shows that every test ran and none was flagged.
pub(super) fn summary_is_clean(out: &RunOutput<'_>) -> bool {
    !NOT_CLEAN.is_match(&combined_output(out))
}

pub(super) fn failed_tests(out: &RunOutput<'_>, summary: &RunSummary) -> Option<Vec<String>> {
    if summary.build_failed {
        return None;
    }
    let text = combined_output(out);
    let names = extract_failed_names(&text)?;
    if names.is_empty() || summary.failed != Some(names.len() as u64) {
        return None;
    }
    Some(names)
}

/// The names of the numbered items of the failure and error sections; `None`
/// when an item-like line breaks the numbering, as one quoted in a message does.
fn extract_failed_names(text: &str) -> Option<Vec<String>> {
    let mut names = Vec::new();
    let mut seen = HashSet::new();
    let mut in_counted_section = false;
    let mut next: u64 = 1;

    for line in text.lines() {
        if COUNTED_SECTION.is_match(line) {
            in_counted_section = true;
            next = 1;
            continue;
        }
        if OTHER_SECTION.is_match(line) || SUMMARY_START.is_match(line) {
            in_counted_section = false;
            continue;
        }
        if !in_counted_section {
            continue;
        }
        if let Some(captures) = NUMBERED_ITEM.captures(line) {
            let number = captures.get(1).and_then(|m| m.as_str().parse::<u64>().ok());
            if number == Some(next) {
                let name = captures[2].to_string();
                if seen.insert(name.clone()) {
                    names.push(name);
                }
                next = next.saturating_add(1);
            } else if TEST_ITEM.is_match(&captures[2]) {
                return None;
            }
        }
    }
    Some(names)
}

pub(super) fn failed_only_argv(argv: &[String], failed: &[String]) -> Option<Vec<String>> {
    let args = super::phpunit_args(argv)?;
    if failed.is_empty() || failed.iter().any(|name| !is_selectable(name)) {
        return None;
    }
    if has_selection_or_early_stop(&args) {
        return None;
    }
    let head = &argv[..argv.len().checked_sub(args.len())?];
    let filter = filter_pattern(failed);
    let mut narrowed = Vec::with_capacity(head.len() + 2 + args.len());
    narrowed.extend(head.iter().cloned());
    narrowed.push("--filter".to_string());
    narrowed.push(filter);
    narrowed.extend(args);
    Some(narrowed)
}

fn is_selectable(name: &str) -> bool {
    !name.contains(['\n', '\r', '\0']) && name.contains("::") && !name.contains(" with data set ")
}

fn has_selection_or_early_stop(args: &[String]) -> bool {
    super::FILTER_FLAGS.iter().any(|flag| has_flag(args, flag))
        || args.iter().any(|word| word.starts_with("--stop-on"))
}

fn filter_pattern(failed: &[String]) -> String {
    let mut seen = HashSet::new();
    let mut branches = Vec::with_capacity(failed.len());
    for name in failed {
        if seen.insert(name.as_str()) {
            branches.push(regex_literal(name).replace('~', r"\~"));
        }
    }
    format!(r"~\A(?:{})\z~", branches.join("|"))
}

#[cfg(test)]
#[path = "failed_tests.rs"]
mod tests;
