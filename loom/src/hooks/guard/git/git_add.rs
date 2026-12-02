//! git-add-guard: refuse a `git add` that would stage loom's state directory,
//! `.loom/work`, or everything around it.

use crate::hooks::guard::context::Context;
use crate::hooks::guard::paths::git_target::git_options;
use crate::hooks::guard::verdict::{Block, Unparsed, Verdict};
use crate::parser::shell_lex::Command;

/// Printed after the tag, which is the whole first line.
const MESSAGE: &str = "
============================================================
  LOOM: BLOCKED - Dangerous git add pattern detected
============================================================

Your command would stage loom's state directory (.loom/work)
which MUST NOT be committed.

BLOCKED PATTERNS:
  - git add -A / git add --all  (stages everything)
  - git add .                    (stages current directory)
  - git add .loom/work           (explicitly stages the state dir)

CORRECT PATTERN:
  git add <specific-files>

Example:
  git add src/main.rs src/lib.rs

WHY: In worktrees, .loom/work is a symlink to shared state.
     Committing it corrupts the main repository for all parallel stages.

============================================================

";

/// Always active: no loom variable, repository or working directory needed.
pub(crate) fn check(ctx: &Context) -> Result<Verdict, Unparsed> {
    let parsed = ctx.parse()?;
    if parsed.commands.iter().any(stages_too_much) {
        return Ok(Verdict::Block(Block::new("dangerous-add", MESSAGE)));
    }
    Ok(Verdict::Allow)
}

/// A `git add` whose arguments stage everything, the current directory or
/// the state directory. After `--` the flags no longer count, but `.` and
/// `.loom/work` are still paths.
fn stages_too_much(command: &Command) -> bool {
    if !command.invokes("git") {
        return false;
    }
    let Some((_, args)) = git_options(command.args()) else {
        return false;
    };
    let Some((subcommand, args)) = args.split_first() else {
        return false;
    };
    if subcommand.value != "add" {
        return false;
    }
    let mut after_dashdash = false;
    for word in args {
        let value = word.value.as_str();
        if !after_dashdash && value == "--" {
            after_dashdash = true;
            continue;
        }
        if !after_dashdash && (value == "--all" || is_all_bundle(value)) {
            return true;
        }
        if value == "." || value == ".loom/work" || value.starts_with(".loom/work/") {
            return true;
        }
    }
    false
}

/// A short-flag bundle holding `A`: `^-[a-zA-Z]*A[a-zA-Z]*$`.
fn is_all_bundle(value: &str) -> bool {
    value
        .strip_prefix('-')
        .is_some_and(|flags| flags.contains('A') && flags.chars().all(|c| c.is_ascii_alphabetic()))
}
