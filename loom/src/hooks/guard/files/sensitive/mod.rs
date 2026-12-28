//! Refuses a tool call that opens a sensitive project file: an env file, a
//! private key, a credential file (`crate::fs::sensitive` names them).
//!
//! This is a guardrail against an agent opening such a file in the ordinary
//! course of its work. It does not contain a hostile process: the check runs
//! before a separate open, and a command can reach a file in ways its text does
//! not show, such as a variable set earlier, a list piped into `xargs`, or a
//! script that reads the file itself. Containment is the sandbox's job.
//!
//! `check` serves the installed hooks of Claude Code, Codex and agy;
//! `refusal` serves the planning sessions' own guard with the same rule. Both
//! also refuse a change to the files that configure the guards (`control`).

mod bash;
mod globbed;
mod judge;
mod links;
mod message;
mod names;
mod recursive;
#[cfg(test)]
mod tests;
mod tools;

use std::path::{Path, PathBuf};

use serde_json::Value;

use self::judge::Judge;
use self::message::Hit;
use super::super::context::Context;
use super::super::paths::containment;
use super::super::registry::interest::blocks_on_unparsed;
use super::super::verdict::{Unparsed, Verdict};
use super::control;
use crate::fs::sensitive::SensitiveFiles;

pub(crate) const NAME: &str = "sensitive-files";

/// The tools whose calls this guard reads. `Glob` is absent because it lists
/// names and never contents.
pub(crate) const TOOLS: &[&str] = &[
    "Read",
    "Grep",
    "Edit",
    "MultiEdit",
    "Write",
    "NotebookEdit",
    "Bash",
    "apply_patch",
];

pub(crate) fn check(ctx: &Context) -> Result<Verdict, Unparsed> {
    let judge = Judge::new(SensitiveFiles::load_quietly, ctx.var("HOME")).within(ctx.process_dir());
    let block = match find(ctx, &judge)? {
        Some(hit) => Some(hit.block(ctx.tool_name())),
        None => control::check(ctx, call_dir(ctx).as_deref())?,
    };
    Ok(block.map_or(Verdict::Allow, Verdict::Block))
}

/// What `control` shares in reading a shell word or command.
pub(super) mod shell {
    use std::path::{Path, PathBuf};

    use glob::Pattern;

    use super::{judge, names};

    pub(in super::super) use super::bash::{
        fed, is_interpreter, joined, MAX_SCRIPT_DEPTH, NAMES_ONLY, SHELLS,
    };

    pub(in super::super) fn absolute_forms(dir: Option<&Path>, text: &str) -> Vec<PathBuf> {
        judge::absolute_forms(dir, text)
    }

    pub(in super::super) fn braces(text: &str) -> Vec<String> {
        names::braces(text)
    }

    pub(in super::super) fn has_glob(text: &str) -> bool {
        names::has_glob(text)
    }

    pub(in super::super) fn pattern(glob: &str) -> Option<Pattern> {
        names::shell_pattern(glob)
    }
}

/// Why the call in `payload` is refused, for a guard that answers in its own
/// format. A relative path resolves against the payload's `cwd`, else `root`.
pub(crate) fn refusal(payload: &Value, root: &Path) -> Option<String> {
    let env = |key: &str| std::env::var(key).ok();
    let ctx = Context::new(Box::new(env), payload.clone(), Some(root.to_path_buf()));
    match check(&ctx) {
        Ok(Verdict::Block(block)) => Some(block.message.trim().to_owned()),
        Ok(_) => None,
        Err(Unparsed) => blocks_on_unparsed(NAME, ctx.command().unwrap_or("")).then(|| {
            "the command names a sensitive file and could not be parsed; fix the quoting and retry"
                .to_owned()
        }),
    }
}

fn find(ctx: &Context, judge: &Judge) -> Result<Option<Hit>, Unparsed> {
    let dir = call_dir(ctx);
    match ctx.tool_name() {
        "Bash" => {
            let parsed = ctx.parse()?;
            let tracked = containment::track(ctx, parsed);
            Ok(bash::judge(judge, ctx, parsed, |index| tracked.dir(index)))
        }
        "apply_patch" => Ok(ctx
            .command()
            .and_then(|patch| tools::patch(judge, patch, dir.as_deref()))),
        _ => Ok(tools::judge(judge, ctx, dir.as_deref())),
    }
}

/// The directory a file tool's relative path starts from.
fn call_dir(ctx: &Context) -> Option<PathBuf> {
    ctx.cwd()
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| ctx.process_dir().map(Path::to_path_buf))
}
