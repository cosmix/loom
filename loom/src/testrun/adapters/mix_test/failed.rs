//! Unproven: written from the documented format of ExUnit output.

use std::sync::LazyLock;

use regex::Regex;

use crate::testrun::recognize::{command_args, has_flag, pattern, strip_ansi};
use crate::testrun::RunOutput;

use super::{BUILD_ERROR, COMMAND, VALUE_FLAGS};

const ABORTED_MARKER: &str = "--max-failures reached, aborting test suite";

/// Flags that select tests, split them or stop a run early, and so cannot merge
/// with line filters.
const BLOCKED_FLAGS: &[&str] = &[
    "--only",
    "--include",
    "--exclude",
    "--failed",
    "--stale",
    "--max-failures",
    "--partitions",
];

/// Options that take no value, so a bare word after one is a test file.
const SWITCHES: &[&str] = &[
    "--all-warnings",
    "--archives-check",
    "--no-archives-check",
    "--breakpoints",
    "-b",
    "--color",
    "--no-color",
    "--compile",
    "--no-compile",
    "--cover",
    "--deps-check",
    "--no-deps-check",
    "--elixir-version-check",
    "--no-elixir-version-check",
    "--force",
    "--listen-on-stdin",
    "--preload-modules",
    "--raise",
    "--start",
    "--no-start",
    "--trace",
    "--warnings-as-errors",
];

static FAILURE_HEADER: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^\s*\d+\) (.+) \(([\w.]+)\)\s*$"));
static FAILURE_LOCATION: LazyLock<Regex> = LazyLock::new(|| pattern(r"^\s+(\S+\.exs):(\d+)\s*$"));
static LOCATION_ARG: LazyLock<Regex> = LazyLock::new(|| pattern(r"^([^:\s]+):(\d+)$"));
static MIX_ERROR: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?m)^\*\* \(Mix\)"));
static RUN_STARTED: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?m)^Running ExUnit with seed:"));
/// An ExUnit total in any form, `3 doctests, 1 test, 0 failures, 1 invalid` included.
static SUMMARY: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^[ \t]*(?:\d+ [a-z]+, )*\d+ failures?\b[^\r\n]*"));

fn clean_output(out: &RunOutput<'_>) -> String {
    format!("{}\n{}", strip_ansi(out.stdout), strip_ansi(out.stderr))
}

pub(super) fn failed_tests(out: &RunOutput<'_>, failed_count: Option<u64>) -> Option<Vec<String>> {
    let expected = failed_count?;
    if expected == 0 {
        return None;
    }
    let text = clean_output(out);
    if some_tests_unaccounted(&text) {
        return None;
    }
    let mut lines = text.lines();
    let mut names = Vec::new();
    while let Some(line) = lines.next() {
        if !FAILURE_HEADER.is_match(line) {
            continue;
        }
        let next = lines.next()?;
        let caps = FAILURE_LOCATION.captures(next)?;
        let file = caps.get(1)?.as_str();
        let line_no = caps.get(2)?.as_str();
        let location = format!("{file}:{line_no}");
        if !names.contains(&location) {
            names.push(location);
        }
    }
    if names.is_empty() || u64::try_from(names.len()).ok() != Some(expected) {
        return None;
    }
    Some(names)
}

/// Whether some tests failed or never ran outside the last total: each app of
/// an umbrella prints its own, and invalid tests are not counted as failures.
fn some_tests_unaccounted(text: &str) -> bool {
    let summaries: Vec<&str> = SUMMARY
        .find_iter(text)
        .map(|found| found.as_str())
        .collect();
    BUILD_ERROR.is_match(text)
        || MIX_ERROR.is_match(text)
        || RUN_STARTED.find_iter(text).count() > summaries.len()
        || summaries.iter().any(|line| line.contains(" invalid"))
}

pub(super) fn stopped_early(out: &RunOutput<'_>) -> bool {
    clean_output(out).contains(ABORTED_MARKER)
}

pub(super) fn failed_only_argv(argv: &[String], failed: &[String]) -> Option<Vec<String>> {
    if failed.is_empty() || failed.iter().any(|name| name.contains(['\n', '\0'])) {
        return None;
    }
    let args = command_args(argv, COMMAND)?;
    let head_len = argv.len().checked_sub(args.len())?;
    let head = argv.get(..head_len)?;
    if has_blocked_flag(&args) {
        return None;
    }
    let grouped = group_locations(failed)?;
    let mut result = head.to_vec();
    result.extend(keep_options(&args)?);
    result.extend(grouped);
    Some(result)
}

fn has_blocked_flag(args: &[String]) -> bool {
    args.iter().any(|word| word == "--") || BLOCKED_FLAGS.iter().any(|flag| has_flag(args, flag))
}

/// The options of `args` with their values, without the file operands; `None`
/// when an unknown option is followed by a word that may be its value.
fn keep_options(args: &[String]) -> Option<Vec<String>> {
    let mut kept = Vec::new();
    let mut words = args.iter().peekable();
    while let Some(word) = words.next() {
        if !word.starts_with('-') {
            continue;
        }
        kept.push(word.clone());
        if VALUE_FLAGS.contains(&word.as_str()) {
            kept.extend(words.next().cloned());
        } else if !word.contains('=')
            && !SWITCHES.contains(&word.as_str())
            && words.peek().is_some_and(|next| !next.starts_with('-'))
        {
            return None;
        }
    }
    Some(kept)
}

fn group_locations(failed: &[String]) -> Option<Vec<String>> {
    let mut grouped: Vec<(String, Vec<String>)> = Vec::new();
    for name in failed {
        let caps = LOCATION_ARG.captures(name)?;
        let file = caps.get(1)?.as_str();
        let line = caps.get(2)?.as_str();
        if let Some((_, lines)) = grouped.iter_mut().find(|(f, _)| f == file) {
            if !lines.iter().any(|existing| existing == line) {
                lines.push(line.to_string());
            }
        } else {
            grouped.push((file.to_string(), vec![line.to_string()]));
        }
    }
    Some(
        grouped
            .into_iter()
            .map(|(file, lines)| format!("{file}:{}", lines.join(":")))
            .collect(),
    )
}

#[cfg(test)]
#[path = "failed_tests.rs"]
mod tests;
