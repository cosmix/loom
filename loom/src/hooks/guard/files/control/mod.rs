//! Refuses a call that writes, replaces, moves, removes or changes the mode of
//! the files that configure and register loom's guards: loom's user config, the
//! installed hook scripts and their registrations, and the loom binary they run.
//! Reading them is allowed.
//!
//! Part of the `sensitive-files` guard, and a guardrail like the rest of it: a
//! script that opens such a file itself passes. Containment is the sandbox's job.
//!
//! An HTTP client given the name of a guard setting is refused as well
//! (`dashboard`). Known gaps: a dashboard write from inline code, a pipe, a
//! variable or a file, and a directory copied over a project's `.claude`.
//!
//! The Claude Code and Codex settings files hold ordinary settings as well, so
//! they are judged by the result of the change (`settings`).

mod bash;
mod dashboard;
mod files;
mod paths;
mod settings;
mod surfaces;
#[cfg(test)]
mod tests;

use std::fs;
use std::path::{Path, PathBuf};

use self::surfaces::{Found, Shared, Surfaces};
use super::super::context::Context;
use super::super::paths::containment;
use super::super::verdict::{Block, Unparsed};

/// Words that show a change concerns hooks when its result cannot be computed:
/// the key itself, the guard whose registration has none, and the variables
/// that move what the hooks use.
const HOOK_WORDS: &[&str] = &["hook", "sensitive-files", "loom_home", "loom_bin"];

/// What a call leaves in the file it changes.
#[derive(Debug, Clone, PartialEq, Eq)]
enum After {
    Unknown,
    Text(String),
    /// The contents of another file.
    CopyOf(PathBuf),
}

/// Why a call is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Refusal {
    /// The call changes the closed file, or a file of the closed directory.
    Closed(String),
    /// The call may change what registers loom's hooks in the settings file.
    Settings(String),
    /// The command writes a setting through loom's dashboard.
    Dashboard,
}

pub(super) fn check(ctx: &Context, dir: Option<&Path>) -> Result<Option<Block>, Unparsed> {
    Ok(find(ctx, dir)?.map(|refusal| refusal.block(ctx.tool_name())))
}

fn find(ctx: &Context, dir: Option<&Path>) -> Result<Option<Refusal>, Unparsed> {
    let surfaces = Surfaces::new(ctx.var("HOME"));
    match ctx.tool_name() {
        "Bash" => {
            let parsed = ctx.parse()?;
            let text = ctx.command().unwrap_or("");
            let concerned = surfaces.concerns(text)
                || dir.is_some_and(|dir| surfaces.concerns_dir(dir))
                || dashboard::mentioned(text)
                || bash::writes_a_file(parsed);
            if !concerned {
                return Ok(None);
            }
            let tracked = containment::track(ctx, parsed);
            Ok(bash::judge(&surfaces, text, parsed, |at| tracked.dir(at)))
        }
        "apply_patch" => Ok(ctx
            .command()
            .and_then(|patch| files::patch(&surfaces, patch, dir))),
        _ => Ok(files::judge(&surfaces, ctx, dir)),
    }
}

/// The refusal of a change to `found` that leaves `after`; `said` is the text of
/// the change, which decides when the result is unknown.
fn refuse(found: Found, after: &After, said: &str) -> Option<Refusal> {
    let Some((kind, file)) = found.shared else {
        return Some(Refusal::Closed(found.path));
    };
    let result = match after {
        After::Unknown => None,
        After::Text(text) => Some(text.clone()),
        After::CopyOf(source) => contents(source),
    };
    let before = file.map(|file| contents(&file).unwrap_or_default());
    let weakened = match (result, before) {
        (Some(result), Some(before)) => settings::weakens(kind, &before, &result),
        (_, before) => {
            let registers = before.is_some_and(|before| settings::registers_loom(&before));
            mentions_hooks(said) || (kind == Shared::ClaudeLocal && registers)
        }
    };
    weakened.then_some(Refusal::Settings(found.path))
}

/// The text of a regular file; reading a device or a pipe may never end.
fn contents(path: &Path) -> Option<String> {
    let regular = fs::metadata(path).is_ok_and(|meta| meta.is_file());
    regular.then(|| fs::read_to_string(path).ok()).flatten()
}

fn mentions_hooks(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    HOOK_WORDS.iter().any(|word| text.contains(word))
}

impl Refusal {
    fn block(self, tool: &str) -> Block {
        const USERS: &str = "Do not look for another way to change it: tell the user what to change and why, and let them make the change or run the command themselves.";
        let (what, subject) = match self {
            Refusal::Closed(path) => (
                format!("this call changes {path}, which configures, registers or runs loom's guards. Reading it is allowed. {USERS}"),
                path,
            ),
            Refusal::Settings(path) => (
                format!("this call may change the hook settings in {path}, or the variables that move loom's config, which keep loom's guards in place. Reading it is allowed. Change a permission or another setting in it with your file edit tool, which is judged by its result. The hook settings are the user's: tell the user what to change and why."),
                path,
            ),
            Refusal::Dashboard => (
                format!("this command writes loom's settings through its dashboard, which is for the user in a browser. Reading them is allowed. {USERS}"),
                "loom dashboard settings".to_owned(),
            ),
        };
        Block::new("guard-files", format!(" LOOM: BLOCKED - {what}"))
            .with_subject(subject)
            .with_tool(tool)
    }
}
