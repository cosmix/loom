//! Unproven: written from the documented format
//! The failed tests of a Gradle test run (default console logging) and the narrowing of its command with `--tests`.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

use super::{gradle_args, is_test_task, VALUE_FLAGS};
use crate::testrun::recognize::{combined_output, has_flag, pattern};
use crate::testrun::{RunOutput, RunSummary};

static FAILED_EVENT: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^(\S[^\r\n]*? > [^\r\n]+?) FAILED[ \t]*\r?$"));
/// A project that did not compile ran no test: Gradle's cause line (Java, Groovy
/// and Scala say `failed`, Kotlin `error`) or the failed compile task.
static NOT_COMPILED: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?m)^> (?:Compilation (?:failed|error)\b|Task :\S*[Cc]ompile\S* FAILED)")
});
static CLASS_NAME: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^[A-Za-z_][A-Za-z0-9_]*(\.[A-Za-z_][A-Za-z0-9_]*)*$"));
static TEST_NAME: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[A-Za-z_][A-Za-z0-9_]*(\(\))?$"));

pub(super) fn failed_tests(out: &RunOutput<'_>, summary: &RunSummary) -> Option<Vec<String>> {
    let text = combined_output(out);
    if NOT_COMPILED.is_match(&text) {
        return None;
    }
    let mut seen = HashSet::new();
    let names: Vec<_> = FAILED_EVENT
        .captures_iter(&text)
        .filter_map(|event| event.get(1))
        .map(|name| name.as_str())
        .filter(|&name| seen.insert(name))
        .map(str::to_owned)
        .collect();
    (!summary.build_failed && !names.is_empty() && summary.failed == Some(names.len() as u64))
        .then_some(names)
}

fn selector_parts(name: &str) -> Option<(&str, &str)> {
    let (class, test) = name.split_once(" > ")?;
    if !CLASS_NAME.is_match(class) || !TEST_NAME.is_match(test) {
        return None;
    }
    Some((class, test.strip_suffix("()").unwrap_or(test)))
}

fn test_task_index(args: &[String]) -> Option<usize> {
    let mut words = args.iter().map(String::as_str).enumerate();
    let mut task = None;
    let mut continue_on_failure = false;
    while let Some((index, word)) = words.next() {
        match word {
            "--continue" => continue_on_failure = true,
            flag if VALUE_FLAGS.contains(&flag) => {
                words.next();
            }
            flag if flag.starts_with('-') => {}
            "clean" => {}
            word if task.is_none() && is_test_task(word) => task = Some((index, word)),
            _ => return None,
        }
    }
    let (index, word) = task?;
    // An unqualified task can run in multiple projects. Without --continue,
    // a failure in one project can leave the other projects untested.
    (word.starts_with(':') || (continue_on_failure && !has_flag(args, "--no-continue")))
        .then_some(index)
}

pub(super) fn failed_only_argv(argv: &[String], failed: &[String]) -> Option<Vec<String>> {
    let args = gradle_args(argv)?;
    if has_flag(&args, "--tests") {
        return None;
    }
    let (first, rest) = failed.split_first()?;
    let parts = selector_parts(first)?;
    // A passing Gradle run can only establish a lower bound of one test.
    if rest.iter().any(|name| selector_parts(name) != Some(parts)) {
        return None;
    }

    let task = test_task_index(&args)?;
    let (class, method) = parts;
    let mut narrowed = argv[..argv.len() - args.len() + task + 1].to_vec();
    narrowed.extend(["--tests".to_owned(), format!("{class}.{method}")]);
    narrowed.extend_from_slice(&args[task + 1..]);
    Some(narrowed)
}

#[cfg(test)]
#[path = "failed_tests.rs"]
mod tests;
