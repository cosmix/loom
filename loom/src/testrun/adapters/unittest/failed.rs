//! Names the failed tests of a `python -m unittest` run (dotted ids) and narrows its argv to them.

use std::sync::LazyLock;

use regex::Regex;

use super::{ADAPTER, COMMAND as WORDS, VALUE_FLAGS};
use crate::testrun::recognize::{combined_output, command_args, has_flag, pattern, positionals};
use crate::testrun::{RunOutput, TestRunnerAdapter};

const DISCOVERY_FLAGS: &[&str] = &[
    "-s",
    "--start-directory",
    "-p",
    "--pattern",
    "-t",
    "--top-level-directory",
];

static HEADER: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?m)^(?:FAIL|ERROR): ([A-Za-z_][A-Za-z0-9_]*) \(([A-Za-z0-9_.]+)\)(?: \(.*\))?$")
});
static DOTTED_ID: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^[A-Za-z_][A-Za-z0-9_]*(\.[A-Za-z_][A-Za-z0-9_]*)+$"));
static SHORT_FAILFAST: LazyLock<Regex> = LazyLock::new(|| pattern(r"^-[A-Za-z]*f"));

pub(super) fn failed_tests(out: &RunOutput<'_>) -> Option<Vec<String>> {
    let text = combined_output(out);
    let summary = text
        .lines()
        .rev()
        .find(|line| line.starts_with("FAILED ("))?;
    // An unexpected success fails the run without a header naming the test.
    if summary.contains("unexpected successes=") {
        return None;
    }

    let mut names = Vec::new();
    for line in text
        .lines()
        .filter(|line| line.starts_with("FAIL: ") || line.starts_with("ERROR: "))
    {
        let header = HEADER.captures(line)?;
        let method = &header[1];
        let path = &header[2];
        if matches!(
            method,
            "setUpClass" | "tearDownClass" | "setUpModule" | "tearDownModule"
        ) || path.starts_with("unittest.loader.")
        {
            return None;
        }
        let suffix = format!(".{method}");
        let id = if path.ends_with(&suffix) {
            path.to_owned()
        } else {
            format!("{path}{suffix}")
        };
        if !DOTTED_ID.is_match(&id) {
            return None;
        }
        if !names.contains(&id) {
            names.push(id);
        }
    }

    (!names.is_empty() && ADAPTER.parse(out).failed == Some(names.len() as u64)).then_some(names)
}

pub(super) fn failed_only_argv(argv: &[String], failed: &[String]) -> Option<Vec<String>> {
    let args = command_args(argv, WORDS)?;
    let head = argv.get(..argv.len().checked_sub(args.len())?)?.to_vec();
    if failed.is_empty() || failed.iter().any(|id| !DOTTED_ID.is_match(id)) {
        return None;
    }
    if positionals(&args, VALUE_FLAGS).contains(&"discover")
        || DISCOVERY_FLAGS.iter().any(|flag| has_flag(&args, flag))
        || args.iter().any(|arg| arg == "--")
    {
        return None;
    }
    // Argparse accepts long option abbreviations and clusters of short flags.
    if args
        .iter()
        .any(|arg| arg.starts_with("--f") || SHORT_FAILFAST.is_match(arg))
    {
        return None;
    }

    let mut narrowed = head;
    let mut words = args.into_iter();
    while let Some(word) = words.next() {
        if word.starts_with('-') && word != "-" {
            let takes_value = VALUE_FLAGS.contains(&word.as_str());
            narrowed.push(word);
            if takes_value {
                narrowed.push(words.next()?);
            }
        }
    }
    narrowed.extend_from_slice(failed);
    Some(narrowed)
}

#[cfg(test)]
#[path = "failed_tests.rs"]
mod tests;
