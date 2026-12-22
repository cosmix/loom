//! Names the failed tests of a `node --test` run (TAP or spec reporter) and narrows its argv to them.

use std::sync::LazyLock;

use regex::Regex;

use crate::testrun::command::regex_literal;
use crate::testrun::recognize::{combined_output, command_args, has_flag, pattern};
use crate::testrun::{RunOutput, TestRunnerAdapter};

use super::{ADAPTER, COMMAND as WORDS};

// The name keeps its trailing spaces: an anchored pattern without them selects a sibling.
static TAP_FAILURE: LazyLock<Regex> = LazyLock::new(|| pattern(r"^( *)not ok [0-9]+ - (.+)$"));
static SPEC_FAILURE: LazyLock<Regex> = LazyLock::new(|| pattern(r"^✖ (.+?) \([0-9.]+m?s\)\s*$"));

pub(super) fn failed_tests(out: &RunOutput<'_>) -> Option<Vec<String>> {
    let count = ADAPTER.parse(out).failed.filter(|count| *count > 0)?;
    let text = combined_output(out);
    let names = if text
        .lines()
        .any(|line| line == "TAP version" || line.starts_with("TAP version "))
    {
        tap_failures(&text)?
    } else {
        spec_failures(&text)?
    };
    (count == names.len() as u64).then_some(names)
}

fn tap_failures(text: &str) -> Option<Vec<String>> {
    let mut names = Vec::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let Some(captures) = TAP_FAILURE.captures(line) else {
            continue;
        };
        let name = &captures[2];
        let directive = name.ends_with(" # TODO") || name.ends_with(" # SKIP");
        if !directive && (is_file(name) || name.contains('\\')) {
            return None;
        }
        let indent = format!("{}  ", &captures[1]);
        if lines
            .next_if(|line| line.strip_prefix(&indent) == Some("---"))
            .is_none()
        {
            continue;
        }
        let mut is_test = false;
        let mut subtests_failed = false;
        loop {
            let line = lines.next()?;
            if line.trim().is_empty() {
                continue;
            }
            let entry = line.strip_prefix(&indent)?;
            if entry == "..." {
                break;
            }
            if !directive && entry.starts_with("exitCode:") {
                return None;
            }
            is_test |= entry == "type: 'test'";
            subtests_failed |= entry == "failureType: 'subtestsFailed'";
        }
        if !directive && !subtests_failed {
            // A suite that failed by itself (a hook threw) is absent from `# fail`,
            // and a rerun by test name would not repeat it.
            if !is_test {
                return None;
            }
            let name = name.to_owned();
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    Some(names)
}

fn spec_failures(text: &str) -> Option<Vec<String>> {
    let mut lines = text.lines();
    lines.find(|line| *line == "✖ failing tests:")?;
    let mut names = Vec::new();
    for captures in lines.filter_map(|line| SPEC_FAILURE.captures(line)) {
        let name = captures[1].to_owned();
        if is_file(&name) {
            return None;
        }
        if !names.contains(&name) {
            names.push(name);
        }
    }
    Some(names)
}

fn is_file(name: &str) -> bool {
    [".js", ".cjs", ".mjs", ".ts", ".mts", ".cts", ".jsx", ".tsx"]
        .iter()
        .any(|extension| name.ends_with(extension))
}

pub(super) fn failed_only_argv(argv: &[String], failed: &[String]) -> Option<Vec<String>> {
    let args = command_args(argv, WORDS)?;
    let head = argv.get(..argv.len().checked_sub(args.len())?)?.to_vec();
    if failed.is_empty()
        || failed
            .iter()
            .any(|name| name.contains(['\n', '\r', '\0', '\\']))
        || [
            "--test-name-pattern",
            "--test-only",
            "--watch",
            "--test-reporter-destination",
        ]
        .iter()
        .any(|flag| has_flag(&args, flag))
    {
        return None;
    }
    let insert_at = args.iter().position(|word| word == "--test")? + 1;
    let explicit_tap = has_tap_reporter(&args)?;

    let mut narrowed = head;
    narrowed.extend_from_slice(&args[..insert_at]);
    // TAP exposes a file with an empty selection as a zero-test plan.
    if !explicit_tap {
        narrowed.push("--test-reporter=tap".into());
    }
    narrowed.extend(
        failed
            .iter()
            .map(|name| format!("--test-name-pattern=^{}$", regex_literal(name))),
    );
    narrowed.extend_from_slice(&args[insert_at..]);
    Some(narrowed)
}

fn has_tap_reporter(args: &[String]) -> Option<bool> {
    let mut explicit_tap = false;
    for (index, word) in args.iter().enumerate() {
        let reporter = if word == "--test-reporter" {
            args.get(index + 1)?.as_str()
        } else if let Some(value) = word.strip_prefix("--test-reporter=") {
            value
        } else {
            continue;
        };
        if reporter != "tap" {
            return None;
        }
        explicit_tap = true;
    }
    Some(explicit_tap)
}

#[cfg(test)]
#[path = "failed_tests.rs"]
mod tests;
