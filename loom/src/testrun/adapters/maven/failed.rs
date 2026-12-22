//! Unproven: written from the documented format
//! The failed tests of a Maven Surefire run (per-method failure lines) and the narrowing of its command with `-Dtest`.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

use super::{has_test_filter, maven_args, runs_tests};
use crate::testrun::accounting::counted;
use crate::testrun::recognize::{combined_output, pattern, sum_matches};
use crate::testrun::{RunOutput, RunSummary};

static METHOD_FAILURE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?m)^\[ERROR\] (\S.*?) -- Time elapsed: [\d.,]+ s <<< (?:FAILURE|ERROR)!\s*$")
});
/// The class a test set's line names; a failure line repeating it is a
/// class-level error and names no method.
static CLASS_SET: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^\[(?:INFO|ERROR|WARNING)\] Tests run: .* --? in (.+?)\s*$"));
static COMPILE_FAILURE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"COMPILATION ERROR|Compilation failure"));
static BUILD_FAILURE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^\[(?:INFO|ERROR)\] BUILD FAILURE\s*$"));
static SKIPPED_MODULE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^\[INFO\] .*\bSKIPPED\s*(?:\[[^\]]*\])?\s*$"));
static CLASS_NAME: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^[A-Za-z_][A-Za-z0-9_]*(\.[A-Za-z_][A-Za-z0-9_]*)*$"));
static METHOD_NAME: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[A-Za-z_][A-Za-z0-9_]*$"));

fn split_test_name(name: &str) -> Option<(&str, &str)> {
    let (class, method) = name.rsplit_once('.')?;
    (CLASS_NAME.is_match(class) && METHOD_NAME.is_match(method)).then_some((class, method))
}

pub(super) fn failed_tests(out: &RunOutput<'_>, summary: &RunSummary) -> Option<Vec<String>> {
    let text = combined_output(out);
    if summary.build_failed || COMPILE_FAILURE.is_match(&text) {
        return None;
    }
    let classes: HashSet<&str> = CLASS_SET
        .captures_iter(&text)
        .filter_map(|capture| Some(capture.get(1)?.as_str()))
        .collect();
    let mut seen = HashSet::new();
    let mut names = Vec::new();
    for capture in METHOD_FAILURE.captures_iter(&text) {
        let name = capture.get(1)?.as_str();
        if !name.contains('.') {
            continue;
        }
        // A failure this rule cannot name (parameterised, inner class, class
        // level) leaves the list incomplete.
        if classes.contains(name) || split_test_name(name).is_none() {
            return None;
        }
        if seen.insert(name) {
            names.push(name.to_owned());
        }
    }
    // A reactor prints one aggregate per module: the names answer for them all.
    let failures = sum_matches(&super::FAILURES, &text)?;
    let failed = failures.saturating_add(sum_matches(&super::ERRORS, &text)?);
    (!names.is_empty() && counted(Some(failed), names.len())).then_some(names)
}

pub(super) fn ran_every_module(out: &RunOutput<'_>) -> bool {
    let text = combined_output(out);
    BUILD_FAILURE.is_match(&text)
        && !SKIPPED_MODULE.is_match(&text)
        && !text.contains("The forked VM terminated")
}

pub(super) fn failed_only_argv(argv: &[String], failed: &[String]) -> Option<Vec<String>> {
    let args = maven_args(argv)?;
    if failed.is_empty()
        || !runs_tests(&args)
        || has_test_filter(&args)
        || args.iter().any(|arg| arg.contains("skipAfterFailureCount"))
    {
        return None;
    }

    let mut classes: Vec<(&str, Vec<&str>)> = Vec::new();
    for name in failed {
        let (class, method) = split_test_name(name)?;
        if let Some((_, methods)) = classes.iter_mut().find(|(name, _)| *name == class) {
            methods.push(method);
        } else {
            classes.push((class, vec![method]));
        }
    }
    let selector = classes
        .into_iter()
        .map(|(class, methods)| format!("{class}#{}", methods.join("+")))
        .collect::<Vec<_>>()
        .join(",");
    let mut narrowed = argv.to_vec();
    narrowed.push(format!("-Dtest={selector}"));
    Some(narrowed)
}

#[cfg(test)]
#[path = "failed_tests.rs"]
mod tests;
