//! Unproven: written from the documented format of XCTest output.

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;

use crate::testrun::command::regex_literal;
use crate::testrun::recognize::{combined_output, command_args, pattern};
use crate::testrun::RunOutput;

use super::COMMAND;

static FAILED_CASE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^Test Case '([^'\s]+)' failed \("));
static SWIFT_TESTING_FAILURE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"✘ Test |Test run with \d+ tests?(?: in \d+ suites?)? failed"));

static CASE_OR_SUITE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^Test (Case|Suite) '(.+)' (started|passed|failed|skipped)\b"));
static CRASH: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?i)exited with (?:unexpected )?signal|fatal error:|program crashed")
});

/// Whether every started test case and suite also ended. A total is printed
/// per class, so a crash later in the run leaves a plausible one behind.
fn all_finished(text: &str) -> bool {
    let mut open: HashMap<(&str, &str), i64> = HashMap::new();
    for caps in CASE_OR_SUITE.captures_iter(text) {
        let (_, [kind, name, state]) = caps.extract();
        *open.entry((kind, name)).or_default() += if state == "started" { 1 } else { -1 };
    }
    open.values().all(|&unended| unended <= 0)
}

/// Whether the output reports a crash or leaves an XCTest case or suite unended.
pub(super) fn died(text: &str) -> bool {
    CRASH.is_match(text) || !all_finished(text)
}

pub(super) fn failed_tests(out: &RunOutput<'_>, failed_count: Option<u64>) -> Option<Vec<String>> {
    let text = combined_output(out);
    // Only XCTest failure lines are extracted; Swift Testing failures cannot be named here.
    if SWIFT_TESTING_FAILURE.is_match(&text) {
        return None;
    }
    // Under `--parallel` a crashed process may leave only the error line.
    if died(&text) {
        return None;
    }

    let mut names = Vec::new();
    for captures in FAILED_CASE.captures_iter(&text) {
        let name = captures[1].to_owned();
        if !names.contains(&name) {
            names.push(name);
        }
    }
    // The total counts failed assertions, which can outnumber failed tests.
    let named_count = u64::try_from(names.len()).ok()?;
    (!names.is_empty() && failed_count == Some(named_count)).then_some(names)
}

pub(super) fn failed_only_argv(argv: &[String], failed: &[String]) -> Option<Vec<String>> {
    if failed.is_empty() || failed.iter().any(|name| name.contains(['\n', '\0'])) {
        return None;
    }

    let args = command_args(argv, COMMAND)?;
    let selectors = failed
        .iter()
        .map(|name| selector(name))
        .collect::<Option<Vec<_>>>()?;

    let mut narrowed = argv[..argv.len() - args.len()].to_vec();
    let mut args = args.into_iter();
    while let Some(word) = args.next() {
        if word == "--filter" {
            args.next();
        } else if !word.starts_with("--filter=") {
            narrowed.push(word);
        }
    }
    narrowed.extend([
        "--filter".to_owned(),
        format!("^({})$", selectors.join("|")),
    ]);
    Some(narrowed)
}

fn selector(name: &str) -> Option<String> {
    let (class, method) = name.rsplit_once('.')?;
    if class.is_empty() || method.is_empty() || name.contains('/') {
        return None;
    }

    // XCTest can print a bare class, while SwiftPM can match a module-qualified class.
    let module = if class.contains('.') {
        ""
    } else {
        r"([^/]*\.)?"
    };
    Some(format!(
        "{module}{}/{}",
        regex_literal(class),
        regex_literal(method)
    ))
}

#[cfg(test)]
#[path = "failed_tests.rs"]
mod tests;
