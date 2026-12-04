//! Keeps a hosted chat's write grant (`plan_session::scope::writes`) equal to what its starter
//! may edit now. The guard runs in Claude Code's hook process, outside the server, so it reads
//! the grant file at each write; the server rewrites that file after every committed role or
//! level change, before the change's request answers.

use anyhow::Context;

use super::lock;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::{Action, Target};
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_session::kind::SessionDir;
use crate::plan_session::scope::writes::{self, WriteGrant};

/// Write a hosted session's grant before it launches. A solo session gets none, which leaves
/// its writes to the session scope alone.
pub(super) fn write_initial(
    ctx: &PlanContext,
    dir: &SessionDir,
    starter: Option<&PersonId>,
) -> anyhow::Result<()> {
    if !ctx.is_hosted() {
        return Ok(());
    }
    let starter = starter.context("a hosted chat needs a starter")?;
    let _held = lock(&ctx.services().chat_state().write_grants);
    writes::write(dir, &grant_for(ctx, starter))
}

/// Rewrite the running chat's grant from the roles and levels committed now. A chat whose
/// starter is unknown may write nothing.
pub(crate) fn refresh(ctx: &PlanContext) {
    if !ctx.is_hosted() {
        return;
    }
    let Some(id) = ctx.services().bridge().and_then(|b| b.chat_session_id()) else {
        return;
    };
    // Held across the read of the roles and the write, so the last writer read the newest.
    let _held = lock(&ctx.services().chat_state().write_grants);
    let starter = super::session_access(ctx, Some(&id)).and_then(|access| access.starter);
    let grant = starter.map_or_else(WriteGrant::default, |starter| grant_for(ctx, &starter));
    let dir = SessionDir::new(ctx.runtime().sessions.join(&id));
    if let Err(error) = writes::write(&dir, &grant) {
        tracing::error!(session = %id, "cannot update the chat's write grant: {error:#}");
    }
}

fn grant_for(ctx: &PlanContext, starter: &PersonId) -> WriteGrant {
    let access = ctx.access();
    let may_edit = |target: &Target| {
        access
            .require_id(starter, target, Action::EditDocuments, false)
            .is_ok()
    };
    let names = ctx.project().tree.feature_names();
    WriteGrant {
        features: names
            .into_iter()
            .filter(|name| may_edit(&Target::Feature(name.clone())))
            .collect(),
        standalone: may_edit(&Target::Standalone),
    }
}

#[cfg(test)]
#[path = "write_grant_tests.rs"]
mod tests;
