#[cfg(test)]
mod tests;

use super::matchers::{check_command, Role};
use crate::hooks::guard::context::Context;
use crate::hooks::guard::stage_file::{self, StageFile};
use crate::hooks::guard::verdict::{Block, Unparsed, Verdict};
use std::path::Path;

pub(crate) const SUBAGENT_VERIFY_MESSAGE: &str =
    " ⛔ BLOCKED: Subagent attempting project-wide verification.

VERIFICATION IS THE MAIN AGENT'S JOB - NOT YOURS:
- Compile the files YOU wrote as often as you need, and format them,
  with the project's own build and formatter commands scoped to those
  files. No linter and no formatter run over the whole project.
- Run the tests for the code YOU wrote, and its module, when you are
  confident your code is ready or your fix is correct. Never the whole
  test suite: the stage's gate runs it.
- Report instead: files changed, assumptions made, anything unresolved.
  The stage's gate compiles, tests, and lints; the MAIN AGENT fixes.
";

/// The running stage's id and `stage_type`, read from its stage file; `None`
/// when the environment names no stage or the file is missing.
fn stage(ctx: &Context) -> Option<(String, String)> {
    let id = ctx.var("LOOM_STAGE_ID")?;
    let work_dir = ctx.var("LOOM_WORK_DIR")?;
    let StageFile::Found(file) = stage_file::find(Path::new(&work_dir), &id) else {
        return None;
    };
    let stage_type = stage_file::frontmatter_field(&file, "stage_type")?;
    Some((id, stage_type))
}

pub(crate) fn check(ctx: &Context) -> Result<Verdict, Unparsed> {
    if ctx.tool_name() != "Bash" || ctx.command().is_none() {
        return Ok(Verdict::Allow);
    }
    let role = if ctx.is_subagent() {
        Role::Subagent
    } else if ctx.in_live_session() {
        Role::Main
    } else {
        return Ok(Verdict::Allow);
    };
    let standard_stage_id = match (role, stage(ctx)) {
        (Role::Main, Some((id, kind))) if kind == "standard" => Some(id),
        (Role::Subagent, Some((_, kind))) if kind == "integration-verify" => {
            return Ok(Verdict::Allow);
        }
        (Role::Main, _) => return Ok(Verdict::Allow),
        (Role::Subagent, _) => None,
    };
    if !ctx
        .parse()?
        .commands
        .iter()
        .any(|command| check_command(role, command).is_some())
    {
        return Ok(Verdict::Allow);
    }
    let block = match standard_stage_id {
        Some(id) => Block::new(
            "gate-once",
            format!(
                " ⛔ BLOCKED: the full suite runs only through loom check {id}; re-check one criterion with loom check {id} --criterion <n>; run your own work with a filtered test"
            ),
        ),
        None => Block::new("subagent-verify", SUBAGENT_VERIFY_MESSAGE),
    };
    Ok(Verdict::Block(block))
}
