//! Unproven: written from the documented format
//! The failed ScalaTest tests of an `sbt test` run and the narrowing of its command with `testOnly`.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

use crate::testrun::recognize::{combined_output, command_args, pattern, positionals};
use crate::testrun::{RunOutput, RunSummary};

use super::{BUILD_ERROR, COMMAND};

static FAILED_CLASS: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^\[error\]\s+([A-Za-z_][\w.$]*)\s*$"));
static SUITE_HEADER: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^\[info\] ([A-Za-z_][\w.$]*):\s*$"));
static FAILED_TEST: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^\[info\] - (.+) \*\*\* FAILED \*\*\*\s*$"));
/// A project's total line. `Error:` totals are matched so that they refuse.
static ANY_TOTAL: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^\[(?:info|error)\] (?:Passed|Failed|Error): Total "));
/// The failures and errors of a total line, whatever categories follow them.
static TOTAL_COUNTS: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"^\[(?:info|error)\] (?:Passed|Failed): Total \d+, Failed (\d+), Errors (\d+), Passed \d+",
    )
});
static VALID_CLASS: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[A-Za-z_][A-Za-z0-9_.]*$"));

/// What the output of a run records about its failures.
struct Scan<'a> {
    /// The classes listed under every `Failed tests:` block.
    classes: Vec<String>,
    /// Each failed test with the suite header above it.
    recorded: Vec<(&'a str, &'a str)>,
}

pub(super) fn failed_tests(out: &RunOutput<'_>, summary: &RunSummary) -> Option<Vec<String>> {
    let text = combined_output(out);
    // `failed` is `None` when `parse` found no total it can read.
    if summary.build_failed || summary.failed.is_none() || BUILD_ERROR.is_match(&text) {
        return None;
    }
    let scan = scan_output(&text)?;

    let mut names = Vec::new();
    let mut seen = HashSet::new();
    let mut named_classes = HashSet::new();
    for (suite, test) in scan.recorded {
        let class = resolve_class(suite, &scan.classes)?;
        named_classes.insert(class);
        push_unique(&mut names, &mut seen, format!("{class} {test}"));
    }

    // An aggregate build prints one total per project, and `parse` reads only
    // the last: the names answer for them all.
    let complete = named_classes.len() == scan.classes.len()
        && total_failures(&text) == u64::try_from(names.len()).ok();
    complete.then_some(names)
}

/// The failures and errors of every project's total line; `None` when a project
/// errored or a total line cannot be read.
fn total_failures(text: &str) -> Option<u64> {
    let mut sum: u64 = 0;
    for line in text.lines().filter(|line| ANY_TOTAL.is_match(line)) {
        let counts = TOTAL_COUNTS.captures(line)?;
        for group in [1, 2] {
            sum = sum.saturating_add(counts.get(group)?.as_str().parse().ok()?);
        }
    }
    Some(sum)
}

fn scan_output(text: &str) -> Option<Scan<'_>> {
    let mut classes = Vec::new();
    let mut seen_classes = HashSet::new();
    let mut recorded = Vec::new();
    let mut current_suite: Option<&str> = None;
    let mut in_failed_classes = false;
    let mut under_subject = false;

    for line in text.lines() {
        if in_failed_classes {
            if let Some(class) = FAILED_CLASS.captures(line).and_then(|c| c.get(1)) {
                push_unique(&mut classes, &mut seen_classes, class.as_str().to_string());
                continue;
            }
            in_failed_classes = false;
        }
        match line.trim_end() {
            "[error] Failed tests:" => {
                in_failed_classes = true;
                continue;
            }
            // A suite that did not run to its end names no test.
            "[error] Error during tests:" => return None,
            _ => {}
        }
        if let Some(suite) = SUITE_HEADER.captures(line).and_then(|c| c.get(1)) {
            current_suite = Some(suite.as_str());
            under_subject = false;
            continue;
        }
        if let Some(test) = FAILED_TEST.captures(line).and_then(|c| c.get(1)) {
            if under_subject {
                return None;
            }
            recorded.push((current_suite?, test.as_str()));
        } else if line.contains("*** FAILED ***") {
            return None;
        }
        under_subject |= is_subject_line(line);
    }
    if classes.is_empty() || recorded.is_empty() {
        return None;
    }
    Some(Scan { classes, recorded })
}

/// An `[info]` line that is neither a result (`- name`) nor indented detail: the
/// subject of a FlatSpec, FunSpec or WordSpec suite, which is part of the names
/// of the tests below it.
fn is_subject_line(line: &str) -> bool {
    line.strip_prefix("[info] ")
        .is_some_and(|rest| !rest.starts_with(' ') && !rest.starts_with("- "))
}

fn resolve_class<'a>(header: &str, classes: &'a [String]) -> Option<&'a str> {
    let mut matches = classes.iter().filter(|class| {
        class.as_str() == header
            || class
                .strip_suffix(header)
                .is_some_and(|prefix| prefix.ends_with('.'))
    });
    let first = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    Some(first.as_str())
}

fn push_unique(items: &mut Vec<String>, seen: &mut HashSet<String>, value: String) {
    if seen.insert(value.clone()) {
        items.push(value);
    }
}

pub(super) fn failed_only_argv(argv: &[String], failed: &[String]) -> Option<Vec<String>> {
    if failed.is_empty() {
        return None;
    }
    let mut args = command_args(argv, COMMAND)?;
    let head = &argv[..argv.len() - args.len()];

    let [task] = positionals(&args, &[])[..] else {
        return None;
    };
    let task_idx = args.iter().position(|word| word == task)?;
    let task = &args[task_idx];
    if !super::is_full_task(task) || task.chars().any(char::is_whitespace) {
        return None;
    }
    let prefix = task.strip_suffix("test")?;

    let (classes, texts) = parse_failed_names(failed)?;
    let test_flags = texts
        .iter()
        .map(|text| format!("-t \"{text}\""))
        .collect::<Vec<_>>()
        .join(" ");
    args[task_idx] = format!("{prefix}testOnly {} -- {test_flags}", classes.join(" "));

    let mut narrowed = Vec::with_capacity(head.len() + args.len());
    narrowed.extend_from_slice(head);
    narrowed.extend(args);
    Some(narrowed)
}

fn parse_failed_names(failed: &[String]) -> Option<(Vec<String>, Vec<String>)> {
    let mut classes = Vec::new();
    let mut seen_classes = HashSet::new();
    let mut texts = Vec::new();
    let mut seen_texts = HashSet::new();

    for name in failed {
        let (class, text) = name.split_once(' ')?;
        if !VALID_CLASS.is_match(class) || !is_valid_test_text(text) {
            return None;
        }
        push_unique(&mut classes, &mut seen_classes, class.to_string());
        push_unique(&mut texts, &mut seen_texts, text.to_string());
    }
    Some((classes, texts))
}

fn is_valid_test_text(text: &str) -> bool {
    !text.is_empty() && text.trim() == text && !text.contains(['"', '\\', ';', '\n', '\r'])
}

#[cfg(test)]
#[path = "failed_tests.rs"]
mod tests;
