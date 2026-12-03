//! Advisory alternatives for shell tools, once per family per session.

mod families;
#[cfg(test)]
mod tests;
mod warnings;

use std::sync::LazyLock;

use regex::Regex;

use crate::hooks::guard::context::Context;
use crate::hooks::guard::session_ledger;
use crate::hooks::guard::verdict::{Unparsed, Verdict};

static KNOWLEDGE_OR_MEMORY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(^|[;&|[:space:]])loom[[:space:]]+(knowledge|memory)[[:space:]]")
        .expect("loom knowledge or memory command pattern")
});

pub(crate) fn check(ctx: &Context) -> Result<Verdict, Unparsed> {
    if ctx.tool_name() != "Bash" {
        return Ok(Verdict::Allow);
    }
    let Some(command) = ctx.command() else {
        return Ok(Verdict::Allow);
    };
    if KNOWLEDGE_OR_MEMORY.is_match(command) {
        return Ok(Verdict::Allow);
    }

    let Some(family) = families::first_match(&ctx.parse()?.commands) else {
        return Ok(Verdict::Allow);
    };
    let ledger = session_ledger::ledger_file(ctx, "tools");
    let key = family.key();
    if session_ledger::count(&ledger, key) > 0 {
        return Ok(Verdict::Allow);
    }
    session_ledger::append(&ledger, &[key]);
    Ok(Verdict::Warn(warnings::text(ctx, family)))
}
