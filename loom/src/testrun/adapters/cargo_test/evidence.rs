//! What a `cargo test` run proves for a later reuse of its pass: the tests the
//! output shows passed, and whether a command is one the impact-selected tests
//! gate's `cargo test` command stands in for. The gate builds only `--lib` (or
//! a `--test <selected>` binary), so only a `--lib` command qualifies: a bare
//! `cargo test` also runs doctests, bins, examples and every integration binary.

use std::sync::LazyLock;

use regex::Regex;

use super::RUNNING;
use crate::testrun::recognize::{combined_output, pattern};
use crate::testrun::RunOutput;

/// `test <name> ... ok`; a `should_panic` test prints `<name> - should panic`.
static OK_LINE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^test (.+?)(?: - should panic(?: with .*)?)? \.\.\. ok\s*$"));

/// `cargo test` options before `--` that take no value and change neither the
/// build nor the set of tests beyond what a name filter does. `--lib` is
/// required by [`selection_equivalent`] and is the only target option.
const CARGO_BARE_FLAGS: &[&str] = &[
    "--lib",
    "--no-fail-fast",
    "-q",
    "--quiet",
    "--locked",
    "--offline",
    "--frozen",
];

/// `cargo test` options before `--` that take one value.
const CARGO_VALUE_FLAGS: &[&str] = &["--manifest-path"];

/// libtest options after `--` that take no value.
const LIBTEST_BARE_FLAGS: &[&str] = &["--exact", "--nocapture", "--show-output", "-q", "--quiet"];

/// The names on `ok` lines, from every test binary of the output; `None` when
/// the output shows no `running N tests` line (a build failure, no output).
pub(super) fn passed_tests(out: &RunOutput<'_>) -> Option<Vec<String>> {
    let text = combined_output(out);
    if !RUNNING.is_match(&text) {
        return None;
    }
    Some(
        OK_LINE
            .captures_iter(&text)
            .map(|caps| caps[1].to_string())
            .collect(),
    )
}

/// Whether `argv` runs `cargo test --lib` with only options an allowlist names,
/// so the gate's command (`cargo test --lib -- --exact <names>`) builds the same
/// configuration under the same environment, covers every target the command
/// runs, and leaves out no test but by name. A command without `--lib`, or with
/// an option the lists do not name, answers `false`.
pub(super) fn selection_equivalent(argv: &[String]) -> bool {
    let [cargo, test, args @ ..] = argv else {
        return false;
    };
    if cargo != "cargo" || test != "test" {
        return false;
    }
    let (cargo_args, libtest_args) = match args.iter().position(|arg| arg == "--") {
        Some(at) => (&args[..at], &args[at + 1..]),
        None => (args, &[][..]),
    };
    cargo_args.iter().any(|arg| arg == "--lib")
        && cargo_args_allowed(cargo_args)
        && libtest_args_allowed(libtest_args)
}

fn cargo_args_allowed(args: &[String]) -> bool {
    let mut words = args.iter();
    while let Some(arg) = words.next() {
        if !arg.starts_with('-') || CARGO_BARE_FLAGS.contains(&arg.as_str()) {
            continue;
        }
        if let Some((flag, value)) = arg.split_once('=') {
            if !(CARGO_VALUE_FLAGS.contains(&flag) && !value.is_empty()) {
                return false;
            }
        } else if !(CARGO_VALUE_FLAGS.contains(&arg.as_str()) && value_word(words.next())) {
            return false;
        }
    }
    true
}

fn libtest_args_allowed(args: &[String]) -> bool {
    let mut words = args.iter();
    while let Some(arg) = words.next() {
        if !arg.starts_with('-') || LIBTEST_BARE_FLAGS.contains(&arg.as_str()) {
            continue;
        }
        let allowed = match arg.as_str() {
            "--test-threads" => words.next().is_some_and(|n| n.parse::<u32>().is_ok()),
            "--skip" => value_word(words.next()),
            _ => arg
                .strip_prefix("--test-threads=")
                .is_some_and(|n| n.parse::<u32>().is_ok()),
        };
        if !allowed {
            return false;
        }
    }
    true
}

/// A value word: present and not itself an option.
fn value_word(word: Option<&String>) -> bool {
    word.is_some_and(|w| !w.is_empty() && !w.starts_with('-'))
}

#[cfg(test)]
#[path = "evidence_tests.rs"]
mod tests;
