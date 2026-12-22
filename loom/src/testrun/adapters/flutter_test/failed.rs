//! Failed-test extraction and `--name` narrowing for `flutter test`.

use std::sync::LazyLock;

use regex::Regex;

use super::COMMAND;
use crate::testrun::command::regex_literal;
use crate::testrun::recognize::{command_args, has_flag, pattern, strip_ansi};
use crate::testrun::RunOutput;

/// Compact reporter rerun line: `--plain-name '<single-quoted test name>'`.
static RERUN_LINE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?m)^To run this test again: .+? -p \S+ --plain-name '((?:[^']|'\\'')*)'[ \t]*\r?$")
});

/// Expanded and failures-only progress failure line: `+N -M: <name> [E]`.
static PROGRESS_FAIL: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?m)^(?:\d{2}:\d{2}(?::\d{2})? )?\+\d+(?: ~\d+)?(?: -\d+)?: (.+) \[E\][ \t]*\r?$")
});

/// Any progress line, with its message.
static PROGRESS_LINE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?:^|[\r\n])(?:\d{2}:\d{2}(?::\d{2})? )?\+\d+(?: [~-]\d+)*: ([^\r\n]*)")
});

/// Distinct failed test names read from `flutter test` output, when every
/// reported failure is selectable and matches `failed_count`.
pub(super) fn failed_tests(out: &RunOutput<'_>, failed_count: Option<u64>) -> Option<Vec<String>> {
    if !ran_to_the_end(out.stdout) {
        return None;
    }
    let text = format!("{}\n{}", strip_ansi(out.stdout), strip_ansi(out.stderr));
    let (names, from_progress) = extract_names(&text);
    if names.is_empty() {
        return None;
    }
    if names
        .iter()
        .any(|name| is_unselectable(name, from_progress))
    {
        return None;
    }
    if failed_count != u64::try_from(names.len()).ok() {
        return None;
    }
    Some(names)
}

/// `argv` narrowed to `failed` with one anchored `--name` regex, keeping all
/// existing flags and operands.
pub(super) fn failed_only_argv(argv: &[String], failed: &[String]) -> Option<Vec<String>> {
    if failed.is_empty() || failed.iter().any(|name| name.contains(['\n', '\r', '\0'])) {
        return None;
    }
    let args = command_args(argv, COMMAND)?;
    if args.iter().any(|word| word == "--") || is_sharded(&args) {
        return None;
    }
    let alternatives: Vec<String> = failed.iter().map(|name| regex_literal(name)).collect();
    let mut narrowed = argv.to_vec();
    narrowed.push("--name".to_string());
    narrowed.push(format!("^({})$", alternatives.join("|")));
    Some(narrowed)
}

fn extract_names(text: &str) -> (Vec<String>, bool) {
    let mut names = Vec::new();
    for captures in RERUN_LINE.captures_iter(text) {
        if let Some(raw) = captures.get(1) {
            push_distinct(&mut names, raw.as_str().replace(r"'\''", "'"));
        }
    }
    if !names.is_empty() {
        return (names, false);
    }
    for captures in PROGRESS_FAIL.captures_iter(text) {
        if let Some(raw) = captures.get(1) {
            push_distinct(&mut names, raw.as_str().to_string());
        }
    }
    (names, true)
}

fn push_distinct(names: &mut Vec<String>, name: String) {
    if !names.contains(&name) {
        names.push(name);
    }
}

/// Whether the last progress line closes a failed run. The counters are
/// cumulative, so a runner that dies midway leaves plausible ones behind.
fn ran_to_the_end(stdout: &str) -> bool {
    let text = strip_ansi(stdout);
    let last = PROGRESS_LINE.captures_iter(&text).last();
    last.is_some_and(|line| line[1].trim_end() == "Some tests failed.")
}

/// A name no `--name` pattern selects: a load or group hook entry, or a
/// progress line's name carrying the runner's path or `[platform]` prefix.
fn is_unselectable(name: &str, from_progress: bool) -> bool {
    name.starts_with("loading ")
        || name.ends_with("(setUpAll)")
        || name.ends_with("(tearDownAll)")
        || (from_progress && name.contains(".dart: "))
        || (from_progress && name.starts_with('[') && name.contains("] "))
}

/// A shard is cut from the tests left after the name filter, so a narrowed
/// run would be split again and skip some of them.
fn is_sharded(args: &[String]) -> bool {
    has_flag(args, "--total-shards") || has_flag(args, "--shard-index")
}

#[cfg(test)]
#[path = "failed_tests.rs"]
mod tests;
