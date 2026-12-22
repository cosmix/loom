//! Names the failed tests of a `mocha` run from its failure summary and narrows its argv to them.

use std::sync::LazyLock;

use regex::Regex;

use super::{ADAPTER, COMMAND as WORDS};
use crate::testrun::command::regex_literal;
use crate::testrun::recognize::{combined_output, command_args, has_flag, pattern};
use crate::testrun::{RunOutput, TestRunnerAdapter};

const FILTER_FLAGS: &[&str] = &["--grep", "-g", "--fgrep", "-f", "--invert", "-i"];
static FAILING_LINE: LazyLock<Regex> = LazyLock::new(|| pattern(r"^\s*[0-9]+ failing\b"));
/// A hook title: `"before all" hook for "x"`, `"after each" hook: name in "suite"`, ...
static HOOK_TITLE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r#""(before|after) (all|each)" hook\b"#));
static ENTRY_HEADER: LazyLock<Regex> = LazyLock::new(|| pattern(r"^  ([0-9]+)\) (.*)$"));
static SHORT_BAIL: LazyLock<Regex> = LazyLock::new(|| pattern(r"^-[A-Za-z]*b"));
/// `-g`, `-f` or `-i`, alone, bundled or with its value attached (`-gfoo`).
/// Only flags without a value may come before that letter.
static SHORT_FILTER: LazyLock<Regex> = LazyLock::new(|| pattern(r"^-[bcSwAG]*[gfi]"));

/// Failed test full titles parsed from mocha's `Base.list` failure summary.
pub(super) fn failed_tests(out: &RunOutput<'_>) -> Option<Vec<String>> {
    let text = combined_output(out);
    let lines: Vec<&str> = text.lines().collect();
    let summary_start = lines.iter().rposition(|line| FAILING_LINE.is_match(line))?;
    let names = parse_summary(&lines[summary_start + 1..])?;
    let expected = ADAPTER.parse(out).failed?;
    (!names.is_empty() && expected == names.len() as u64).then_some(names)
}

/// Narrow a mocha invocation to `failed` using an anchored `--grep` alternation.
pub(super) fn failed_only_argv(argv: &[String], failed: &[String]) -> Option<Vec<String>> {
    if failed.is_empty() || failed.iter().any(|name| name.contains(['\n', '\r', '\0'])) {
        return None;
    }
    let args = command_args(argv, WORDS)?;
    let mut head = argv.get(..argv.len().checked_sub(args.len())?)?.to_vec();
    // Words after a bare `--` are spec files, the appended `--grep` among them.
    if FILTER_FLAGS.iter().any(|flag| has_flag(&args, flag))
        || args
            .iter()
            .any(|word| word == "--" || SHORT_FILTER.is_match(word))
        || stops_early(&args)
    {
        return None;
    }
    let pattern = grep_pattern(failed);
    head.extend(args);
    head.push("--grep".to_string());
    head.push(pattern);
    Some(head)
}

/// Extract distinct full titles from the lines after `N failing`.
fn parse_summary(lines: &[&str]) -> Option<Vec<String>> {
    let mut names = Vec::new();
    let mut index = 0;
    while let Some(line) = lines.get(index) {
        let Some(captures) = ENTRY_HEADER.captures(line) else {
            index += 1;
            continue;
        };
        index += 1;
        let name = entry_title(captures.get(2)?.as_str(), lines, &mut index)?;
        if name.is_empty() || HOOK_TITLE.is_match(&name) {
            return None;
        }
        if !names.contains(&name) {
            names.push(name);
        }
    }
    (!names.is_empty()).then_some(names)
}

/// The text of `line` when it begins with `indent` spaces and a non-space char.
fn indented_title(line: &str, indent: usize) -> Option<&str> {
    let spaces = line.bytes().take_while(|&byte| byte == b' ').count();
    if spaces != indent {
        return None;
    }
    let rest = &line[indent..];
    rest.starts_with(|ch: char| !ch.is_whitespace())
        .then_some(rest)
}

/// The full title of the entry that starts with `first`: one title level per
/// line up to the one ending in `:`, followed by a blank line or the error at
/// five spaces or more. `None` when the block is shaped otherwise (a title
/// holding a newline, or a `:` line above what may be a deeper level), since the
/// name could then be cut.
fn entry_title<'a>(first: &'a str, lines: &[&'a str], index: &mut usize) -> Option<String> {
    let mut titles = vec![first];
    loop {
        let last = titles.last_mut()?;
        if let Some(title) = last.strip_suffix(':') {
            *last = title;
            break;
        }
        titles.push(indented_title(lines.get(*index)?, 5 + 2 * titles.len())?);
        *index += 1;
    }
    let deeper = 5 + 2 * titles.len();
    let closed = lines.get(*index).is_none_or(|next| {
        next.trim().is_empty()
            || (next.starts_with("     ") && indented_title(next, deeper).is_none())
    });
    closed.then(|| titles.join(" "))
}

/// Whether mocha was told to bail after the first failure.
fn stops_early(args: &[String]) -> bool {
    has_flag(args, "--bail") || args.iter().any(|word| SHORT_BAIL.is_match(word))
}

/// Exact-match `--grep` pattern covering every name in `failed`.
fn grep_pattern(failed: &[String]) -> String {
    let alternatives: Vec<String> = failed.iter().map(|name| regex_literal(name)).collect();
    format!("^(?:{})$", alternatives.join("|"))
}

#[cfg(test)]
#[path = "failed_tests.rs"]
mod tests;
