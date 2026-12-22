use std::sync::LazyLock;

use regex::Regex;

use super::COMMAND;
use crate::testrun::command::regex_literal;
use crate::testrun::recognize::{combined_output, command_args, has_flag, pattern};
use crate::testrun::RunOutput;

static FAILED_HEADER: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^The following tests FAILED:[ \t]*\r?$"));
static ENTRY_START: LazyLock<Regex> = LazyLock::new(|| pattern(r"^ *\d+ - "));
static UNLABELLED: LazyLock<Regex> = LazyLock::new(|| pattern(r"^ *\d+ - (.+) \([^()]*\)$"));
/// A parenthesised group with text after it: where labels may start.
static GAP: LazyLock<Regex> = LazyLock::new(|| pattern(r"\([^()]*\)( +)"));
/// The column, counted after ctest's leading tab, where a test's labels start;
/// an entry that reaches it has one space before them. Seen in ctest 4.2.3.
const LABEL_COLUMN: usize = 56;

/// The test name of a failed-list entry; `None` when the line can be read two ways.
fn entry_name(entry: &str) -> Option<&str> {
    let mut long_gaps = Vec::new();
    let mut unknown_padding = false;
    for spaces in GAP.captures_iter(entry).filter_map(|gap| gap.get(1)) {
        let column = entry[..spaces.end()].chars().count();
        if spaces.len() > 1 && column == LABEL_COLUMN {
            return name_of(&entry[..spaces.start()]);
        }
        unknown_padding |= spaces.len() > 1;
        if column >= LABEL_COLUMN {
            long_gaps.push(spaces.start());
        }
    }
    match long_gaps.as_slice() {
        _ if unknown_padding => None,
        [] => name_of(entry),
        [end] if !entry.ends_with(')') => name_of(&entry[..*end]),
        _ => None,
    }
}

fn name_of(entry: &str) -> Option<&str> {
    Some(UNLABELLED.captures(entry)?.get(1)?.as_str())
}

pub(super) fn failed_tests(out: &RunOutput<'_>, failed_count: Option<u64>) -> Option<Vec<String>> {
    let text = combined_output(out);
    let header = FAILED_HEADER.find_iter(&text).last()?;
    let mut names = Vec::new();
    for line in text[header.end()..].lines().skip(1) {
        let entry = line.strip_prefix('\t').unwrap_or(line).trim_end();
        if !ENTRY_START.is_match(entry) {
            break;
        }
        let name = entry_name(entry)?.to_owned();
        if !names.contains(&name) {
            names.push(name);
        }
    }
    (!names.is_empty() && failed_count == Some(names.len() as u64)).then_some(names)
}

const INCOMPATIBLE_FLAGS: &[&str] = &[
    "--rerun-failed",
    "-I",
    "--tests-information",
    "-N",
    "--show-only",
    "--stop-on-failure",
    "--stop-time",
    "--preset",
    "--script",
    "--script-new-process",
];

pub(super) fn failed_only_argv(argv: &[String], failed: &[String]) -> Option<Vec<String>> {
    if failed.is_empty() || failed.iter().any(|name| name.contains(['\n', '\0'])) {
        return None;
    }
    let args = command_args(argv, COMMAND)?;
    // `-I` takes a joined value; `-S` and `-SP` run a script that may stop early.
    if INCOMPATIBLE_FLAGS.iter().any(|flag| has_flag(&args, flag))
        || args
            .iter()
            .any(|arg| arg.starts_with("-I") || arg.starts_with("-S"))
    {
        return None;
    }
    let mut narrowed = argv[..argv.len() - args.len()].to_vec();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-R" | "--tests-regex" => {
                args.next();
            }
            _ if arg.starts_with("-R") || arg.starts_with("--tests-regex=") => {}
            _ => narrowed.push(arg),
        }
    }
    let names = failed
        .iter()
        .map(|name| regex_literal(name))
        .collect::<Vec<_>>()
        .join("|");
    narrowed.extend(["-R".to_owned(), format!("^({names})$")]);
    Some(narrowed)
}

#[cfg(test)]
#[path = "failed_tests.rs"]
mod tests;
