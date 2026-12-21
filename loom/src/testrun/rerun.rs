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
const EARLY_STOP_FLAGS: [&str; 7] = [
    "-x",
    "--exitfirst",
    "--maxfail",
    "-failfast",
    "--failfast",
    "--bail",
    "--fail-fast",
];

/// Whether the original run may have stopped before running every test.
/// `cargo nextest` stops at the first failure unless `--no-fail-fast` is given.
/// Plain `cargo test` also does, but argv cannot show it and the by-name rerun
/// of its failures is accepted; revisit when the rerun reads the original
/// output for a skipped target.
fn stops_early(sole: &SoleInvocation) -> bool {
    let flagged = sole.argv.iter().any(|word| {
        let name = word.split('=').next().unwrap_or(word);
        EARLY_STOP_FLAGS.contains(&name) && !word.ends_with("=false")
    });
    flagged
        || (sole.adapter.name() == "cargo-nextest"
            && !sole.argv.iter().any(|word| word == "--no-fail-fast"))
}
