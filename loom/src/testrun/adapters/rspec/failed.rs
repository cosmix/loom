//! Unproven: written from the documented format
//! Names the failed examples of an `rspec` run (full descriptions) and narrows its argv to them.

use std::sync::LazyLock;

use regex::Regex;

use super::{ADAPTER, COMMAND as WORDS, FILTER_FLAGS, OUTSIDE_ERROR, VALUE_FLAGS};
use crate::testrun::command::exact_ruby_regex;
use crate::testrun::recognize::{combined_output, command_args, has_flag, pattern, positionals};
use crate::testrun::{RunOutput, TestRunnerAdapter};

// The name keeps its trailing spaces: an exact pattern without them selects a sibling.
static FAILURE_HEADER: LazyLock<Regex> = LazyLock::new(|| pattern(r"^  [0-9]+\) (.+)$"));
/// A short cluster that selects or stops: `-cn`, `-efoo`, `-tfast`, `-Pglob`.
/// Only flags without a value may come before that letter.
static SHORT_REFUSED: LazyLock<Regex> = LazyLock::new(|| pattern(r"^-[bcwdXhv]*[neEtP]"));

/// The full descriptions of the failed examples in `out`, in first-seen order,
/// or `None` when `out` holds no readable `Failures:` section, names a hook
/// error or an error outside of examples, or disagrees with the adapter's
/// failure count.
pub(super) fn failed_tests(out: &RunOutput<'_>) -> Option<Vec<String>> {
    let text = combined_output(out);
    if OUTSIDE_ERROR.is_match(&text) {
        return None;
    }
    let section = failures_section(&text)?;
    let mut names = Vec::new();
    let mut lines = section.into_iter().peekable();
    while let Some(line) = lines.next() {
        let Some(captures) = FAILURE_HEADER.captures(line) else {
            continue;
        };
        let name = &captures[1];
        // A description holding a newline continues on an unindented line.
        let cut = lines
            .peek()
            .is_some_and(|next| !next.is_empty() && !next.starts_with("     "));
        if cut || name.ends_with(" FIXED") || is_hook_error(name) {
            return None;
        }
        let name = name.to_string();
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let summary = ADAPTER.parse(out);
    if summary.build_failed || names.is_empty() {
        return None;
    }
    (summary.failed == u64::try_from(names.len()).ok()).then_some(names)
}

/// The lines between `Failures:` and the next line starting with `Finished in`.
fn failures_section(text: &str) -> Option<Vec<&str>> {
    let mut in_section = false;
    let mut lines = Vec::new();
    for line in text.lines() {
        if !in_section {
            if line.trim_end() == "Failures:" {
                in_section = true;
            }
            continue;
        }
        if line.starts_with("Finished in") {
            break;
        }
        lines.push(line);
    }
    in_section.then_some(lines)
}

fn is_hook_error(name: &str) -> bool {
    name.contains("error occurred in") || name.starts_with("An error occurred")
}

/// `argv` narrowed to the examples named in `failed` with repeated `-E`
/// patterns, keeping every other argument verbatim.
pub(super) fn failed_only_argv(argv: &[String], failed: &[String]) -> Option<Vec<String>> {
    if failed.is_empty() || failed.iter().any(|name| name.contains(['\n', '\0'])) {
        return None;
    }
    let args = command_args(argv, WORDS)?;
    let mut narrowed = argv.get(..argv.len().checked_sub(args.len())?)?.to_vec();
    // Words appended after a bare `--` are not read as options.
    if args.iter().any(|word| word == "--")
        || has_existing_selection(&args)
        || args.iter().any(|word| SHORT_REFUSED.is_match(word))
        || stops_early(&args)
    {
        return None;
    }
    narrowed.extend(args);
    for name in failed {
        narrowed.push("-E".to_string());
        narrowed.push(exact_ruby_regex(name));
    }
    Some(narrowed)
}

fn has_existing_selection(args: &[String]) -> bool {
    FILTER_FLAGS.iter().any(|flag| has_flag(args, flag))
        || positionals(args, VALUE_FLAGS)
            .into_iter()
            .any(has_location_or_id)
}

fn has_location_or_id(operand: &str) -> bool {
    operand.contains('[')
        || operand
            .as_bytes()
            .windows(2)
            .any(|pair| pair[0] == b':' && pair[1].is_ascii_digit())
}

fn stops_early(args: &[String]) -> bool {
    // `--ne…` abbreviates `--next-failure`.
    args.iter()
        .any(|word| word.starts_with("--ne") || word.starts_with("--fail-f"))
}

#[cfg(test)]
#[path = "failed_tests.rs"]
mod tests;
