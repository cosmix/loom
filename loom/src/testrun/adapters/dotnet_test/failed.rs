//! The failed tests of a `dotnet test` run (VSTest console logger with xUnit.net) and the narrowing of its command.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

use crate::testrun::recognize::{combined_output, command_args, pattern, split_double_dash};
use crate::testrun::{RunOutput, RunSummary};

use super::{has_option, vstest_escape, COMMAND};

static FAILURE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^\[xUnit\.net \d+:\d+:\d+(?:\.\d+)?\]\s+(.+?) \[FAIL\]\s*$"));

/// A coded MSBuild or compiler error (`error CS0103:`): a project that did not
/// build ran no test, whatever another project's summary says.
static BUILD_DIAGNOSTIC: LazyLock<Regex> = LazyLock::new(|| pattern(r": error [A-Z]+[0-9]+:"));

pub(super) fn failed_tests(out: &RunOutput<'_>, summary: &RunSummary) -> Option<Vec<String>> {
    if summary.build_failed {
        return None;
    }
    let text = combined_output(out);
    if BUILD_DIAGNOSTIC.is_match(&text) {
        return None;
    }
    let mut seen = HashSet::new();
    let names: Vec<_> = text
        .lines()
        .filter_map(|line| FAILURE.captures(line)?.get(1).map(|name| name.as_str()))
        .filter(|name| seen.insert(*name))
        .map(str::to_owned)
        .collect();
    (!names.is_empty() && summary.failed == Some(names.len() as u64)).then_some(names)
}

pub(super) fn ran_to_the_end(out: &RunOutput<'_>) -> bool {
    !combined_output(out).lines().any(|line| {
        let line = line.to_ascii_lowercase();
        line.contains("test run was aborted") || line.contains("test run aborted")
    })
}

pub(super) fn failed_only_argv(argv: &[String], failed: &[String]) -> Option<Vec<String>> {
    let args = command_args(argv, COMMAND)?;
    let (options, _) = split_double_dash(&args);
    if refuses(&args, options, failed) {
        return None;
    }

    let selector = failed
        .iter()
        .map(|name| format!("DisplayName={}", vstest_escape(name)))
        .collect::<Vec<_>>()
        .join("|");
    let head_len = argv.len() - args.len();
    let mut narrowed = argv.to_vec();
    let mut filters = options.iter().enumerate().filter(|(_, word)| {
        *word == "--filter" || word.starts_with("--filter=") || word.starts_with("--filter:")
    });
    match (filters.next(), filters.next()) {
        (_, Some(_)) => return None,
        (None, None) => {
            let insert_at = head_len + options.len();
            narrowed.splice(insert_at..insert_at, ["--filter".into(), selector]);
        }
        (Some((index, option)), None) => {
            let (value_index, prefix, value) = if option == "--filter" {
                (index + 1, "", options.get(index + 1)?.as_str())
            } else {
                let (prefix, value) = option.split_at("--filter=".len());
                (index, prefix, value)
            };
            if value.is_empty() {
                return None;
            }
            narrowed[head_len + value_index] = format!("{prefix}({value})&({selector})");
        }
    }
    Some(narrowed)
}

/// Whether the names or the command rule a rerun by name out: a name no filter
/// can carry, a listing, or a setting that ends the run early. Stop settings
/// count on either side of `--`.
fn refuses(args: &[String], options: &[String], failed: &[String]) -> bool {
    failed.is_empty()
        || failed
            .iter()
            .any(|name| name.is_empty() || name.contains(['\n', '\r', '\0']))
        || ["--list-tests", "-t"]
            .iter()
            .any(|flag| has_option(options, flag))
        || ["--stop-on-fail", "--maximum-failed-tests"]
            .iter()
            .any(|flag| has_option(args, flag))
        || args.iter().any(|word| {
            let word = word.to_ascii_lowercase();
            word.contains("stoponfail") || word.contains("stoponerror")
        })
}

#[cfg(test)]
#[path = "failed_tests.rs"]
mod tests;
