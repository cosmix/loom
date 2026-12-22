//! Names the failed tests of a `bun test` run and narrows its argv to them.

use std::sync::LazyLock;

use regex::Regex;

use super::{ADAPTER, COMMAND as WORDS};
use crate::testrun::command::regex_literal;
use crate::testrun::recognize::{combined_output, command_args, has_flag, pattern};
use crate::testrun::{RunOutput, TestRunnerAdapter};

static FAIL_LINE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^(?:\(fail\)|✗) (.+?) \[[0-9.]+ ?(?:ms|s|µs|us|ns)\]\s*$"));
/// The summary's count of errors raised outside of a test.
static ERRORS_LINE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^[ \t]*[1-9][0-9]* errors?[ \t]*$"));
/// `-t` with its value attached, alone or bundled (`-tfoo`, `-utfoo`).
static SHORT_NAME: LazyLock<Regex> = LazyLock::new(|| pattern(r"^-[A-Za-z]*t"));

pub(super) fn failed_tests(out: &RunOutput<'_>) -> Option<Vec<String>> {
    let text = combined_output(out);
    if ERRORS_LINE.is_match(&text) {
        return None;
    }
    let mut names = Vec::new();
    for capture in FAIL_LINE.captures_iter(&text) {
        let name = capture[1].to_owned();
        if !names.contains(&name) {
            names.push(name);
        }
    }
    // Bun names a describe-level hook failure `(unnamed)`, which `-t` never selects.
    if names
        .iter()
        .any(|name| name == "(unnamed)" || name.ends_with(" > (unnamed)"))
    {
        return None;
    }
    (!names.is_empty() && ADAPTER.parse(out).failed == Some(names.len() as u64)).then_some(names)
}

pub(super) fn failed_only_argv(argv: &[String], failed: &[String]) -> Option<Vec<String>> {
    if failed.is_empty() || failed.iter().any(|name| name.contains(['\n', '\0'])) {
        return None;
    }
    let args = command_args(argv, WORDS)?;
    // Bun ignores a `-t` that follows a bare `--`.
    if has_flag(&args, "--test-name-pattern")
        || args
            .iter()
            .any(|word| word == "--" || SHORT_NAME.is_match(word))
    {
        return None;
    }
    let mut head = argv.get(..argv.len().checked_sub(args.len())?)?.to_vec();
    let selectors: Vec<_> = failed
        .iter()
        .map(|name| {
            // Bun prints ` > ` between describe titles and matches that boundary as a space.
            // The same text can also appear literally in a title.
            let parts: Vec<_> = name.split(" > ").map(regex_literal).collect();
            format!("^{}$", parts.join("(?: > | )"))
        })
        .collect();
    head.extend(args);
    head.extend(["-t".to_string(), selectors.join("|")]);
    Some(head)
}

#[cfg(test)]
#[path = "failed_tests.rs"]
mod tests;
