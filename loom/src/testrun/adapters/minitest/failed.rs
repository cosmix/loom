//! Names the failed tests of a Minitest run (`Class#method`) and narrows a `ruby` test-file argv to them.

use std::sync::LazyLock;

use regex::Regex;

use crate::testrun::command::regex_literal;
use crate::testrun::recognize::{combined_output, command_args, pattern};
use crate::testrun::{RunOutput, TestRunnerAdapter};

use super::ADAPTER;

const WORDS: &[&str] = &["ruby"];

/// Group 1 is a `Failure:` title, which prints a ` [file:line]` location; group 2
/// is an `Error:` title, which prints none, so a bracketed suffix is its name.
static FAILED_BLOCK: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"(?m)^ *[0-9]+\) (?:",
        r"Failure:\n(.+?)(?: \[[^\]\n]*:[0-9]+\])?",
        r"|Error:\n(.+?)",
        r"):[ \t]*$",
    ))
});
/// Minitest's notice of a run cut short, whose trailer counts only what ran.
static INTERRUPTED: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^Interrupted\. Exiting\.\.\."));
/// A plugin's `-f`, alone or bundled (`-vf`, `-fv`).
static SHORT_STOP: LazyLock<Regex> = LazyLock::new(|| pattern(r"^-[A-Za-z]*f"));
/// `-n`, alone or bundled (`-vn`).
static SHORT_NAME: LazyLock<Regex> = LazyLock::new(|| pattern(r"^-[A-Za-z]*n"));

pub(super) fn failed_tests(out: &RunOutput<'_>) -> Option<Vec<String>> {
    let text = combined_output(out);
    if INTERRUPTED.is_match(&text) {
        return None;
    }
    let mut names = Vec::new();
    for captures in FAILED_BLOCK.captures_iter(&text) {
        let name = captures.get(1).or_else(|| captures.get(2))?;
        let name = name.as_str().to_string();
        if !names.contains(&name) {
            names.push(name);
        }
    }
    if names.is_empty() {
        return None;
    }
    let expected = ADAPTER.parse(out).failed?;
    (expected == names.len() as u64).then_some(names)
}

pub(super) fn failed_only_argv(argv: &[String], failed: &[String]) -> Option<Vec<String>> {
    if failed.is_empty() || failed.iter().any(|name| name.contains(['\n', '\0'])) {
        return None;
    }
    super::ruby_test_args(argv)?;
    if super::has_test_assignment(argv) {
        return None;
    }
    let args = command_args(argv, WORDS)?;
    let after = after_test_file(&args);
    // Minitest ignores a `-n` that follows a bare `--`.
    if super::has_name_filter(&args)
        || after.iter().any(|word| word == "--")
        || selects_by_name(after)
        || stops_early(after)
    {
        return None;
    }
    let mut out = argv.get(..argv.len().checked_sub(args.len())?)?.to_vec();
    out.extend(args);
    let patterns: Vec<String> = failed.iter().map(|name| regex_literal(name)).collect();
    out.push("-n".to_string());
    out.push(format!("/^(?:{})$/", patterns.join("|")));
    Some(out)
}

fn after_test_file(args: &[String]) -> &[String] {
    let mut index = 0;
    let mut after_double_dash = false;
    while let Some(word) = args.get(index) {
        if !after_double_dash && word == "--" {
            after_double_dash = true;
            index += 1;
            continue;
        }
        if !after_double_dash && word.starts_with('-') && word != "-" {
            index += if super::RUBY_VALUE_FLAGS.contains(&word.as_str()) {
                2
            } else {
                1
            };
            continue;
        }
        if super::is_test_file(word) {
            return &args[index + 1..];
        }
        index += 1;
    }
    &[]
}

/// A bundled `-n` or an abbreviated `--name`.
fn selects_by_name(after: &[String]) -> bool {
    after
        .iter()
        .any(|word| SHORT_NAME.is_match(word) || word == "--n" || word.starts_with("--na"))
}

/// `--f…` covers `--fail-fast` and its abbreviations.
fn stops_early(after: &[String]) -> bool {
    after
        .iter()
        .any(|word| SHORT_STOP.is_match(word) || word.starts_with("--f"))
}

#[cfg(test)]
#[path = "failed_tests.rs"]
mod tests;
