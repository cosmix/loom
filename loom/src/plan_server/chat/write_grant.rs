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
    write_current(ctx, dir, || grant_for(ctx, starter))
}

/// `refresh` rewrites each authoring session's grant from the roles and levels committed now.
/// A chat whose starter is unknown may write nothing.
pub(crate) fn refresh(ctx: &PlanContext) {
    if !ctx.is_hosted() {
        return;
    }
    let Some(bridge) = ctx.services().bridge() else {
        return;
    };
    for (id, kind, _) in bridge.sessions() {
        if kind == crate::plan_session::kind::SessionKind::Authoring {
            refresh_session(ctx, &id);
        }
    }
}

fn refresh_session(ctx: &PlanContext, id: &str) {
    let dir = SessionDir::new(ctx.runtime().sessions.join(id));
    let grant = || {
        super::session_access(ctx, id)
            .and_then(|access| access.starter)
            .map_or_else(WriteGrant::default, |starter| grant_for(ctx, &starter))
    };
    if let Err(error) = write_current(ctx, &dir, grant) {
        tracing::error!(session = %id, "cannot update the chat's write grant: {error:#}");
    }
}

// Read roles with no chat lock. If another refresh wrote meanwhile, recompute so an
// older read cannot overwrite its newer grant.
fn write_current(
    ctx: &PlanContext,
    dir: &SessionDir,
    grant: impl Fn() -> WriteGrant,
) -> anyhow::Result<()> {
    let generation = &ctx.services().chat_state().write_grants;
    loop {
        let before = *lock(generation);
        let current = grant();
        let mut held = lock(generation);
        if *held == before {
            writes::write(dir, &current)?;
            *held = held.wrapping_add(1);
            return Ok(());
        }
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
