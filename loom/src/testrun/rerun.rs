//! Recognize a criterion that can rerun individual failed tests.

use std::path::{Path, PathBuf};

use crate::parser::shell_lex::{lex, simple_commands};

use super::{command, recognize, registry, TestRunnerAdapter};

/// One test-runner command and the directory it runs in.
pub struct SoleInvocation {
    pub dir: PathBuf,
    pub argv: Vec<String>,
    pub adapter: &'static dyn TestRunnerAdapter,
}

/// Find the runner when the criterion contains one invocation with optional
/// directory changes and no package-script expansion.
pub fn sole_runner_invocation(command: &str, cwd: &Path) -> Option<SoleInvocation> {
    if command.contains(['$', '`', '{', '}', '~', '*', '?', '[', '|', ';', '<', '>'])
        || command.replace("&&", "").contains('&')
    {
        return None;
    }

    let tokens = lex(command);
    let mut commands = simple_commands(&tokens);
    commands
        .retain(|simple| !matches!(simple.words.as_slice(), [cd, _] if cd.command_name() == "cd"));
    let [raw] = commands.as_slice() else {
        return None;
    };

    let mut located = recognize::located_invocations(command, cwd);
    if located.len() != 1 {
        return None;
    }
    let (dir, argv) = located.pop()?;
    if !argv
        .iter()
        .map(String::as_str)
        .eq(raw.words.iter().map(|word| word.value.as_str()))
    {
        return None;
    }
    let adapter = registry::all()
        .iter()
        .copied()
        .find(|adapter| adapter.recognizes(&argv))?;
    Some(SoleInvocation { dir, argv, adapter })
}

/// Render the criterion with only its failed tests selected.
pub fn narrowed_command(sole: &SoleInvocation, cwd: &Path, failed: &[String]) -> Option<String> {
    if stops_early(sole) {
        return None;
    }
    let argv = sole.adapter.failed_only_argv(&sole.argv, failed)?;
    let words = command::shell_words(argv.iter().map(String::as_str));
    let narrowed = if sole.dir == cwd {
        words
    } else {
        let rel = sole.dir.strip_prefix(cwd).ok()?;
        format!("cd {} && {words}", command::shell_word(rel.to_str()?))
    };
    (!narrowed.contains('\n')).then_some(narrowed)
}

/// Flags that end a run at the first failure: a narrowed pass of the names it
/// reran would then stand for tests that never ran.
const EARLY_STOP_FLAGS: [&str; 9] = [
    "-x",
    "--exitfirst",
    "--maxfail",
    "-failfast",
    "--failfast",
    "-test.failfast",
    "--test.failfast",
    "--bail",
    "--fail-fast",
];

/// Whether argv shows the original run may have stopped before running every
/// test, in a flag or in an assignment before the runner
/// (`GOFLAGS=-failfast`); each flag of an assignment is read on its own. `-b`
/// is jest's `--bail`. `cargo nextest` stops at the first failure unless
/// `--no-fail-fast` is given. A stop that argv cannot show (plain `cargo test`
/// stops at the first failing target) is judged where the names are recorded,
/// by [`TestRunnerAdapter::names_every_failure`].
fn stops_early(sole: &SoleInvocation) -> bool {
    let jest = sole.adapter.name() == "jest";
    let mut flags = sole.argv.iter().flat_map(|word| word.split_whitespace());
    let flagged = flags.any(|flag| {
        !flag.ends_with("=false")
            && flag
                .split('=')
                .any(|part| EARLY_STOP_FLAGS.contains(&part) || (jest && part == "-b"))
    });
    flagged
        || (sole.adapter.name() == "cargo-nextest"
            && !sole.argv.iter().any(|word| word == "--no-fail-fast"))
}
