//! The solo arm of the acting-person seam: who may write, and the authoring a start takes.
//!
//! Hosted nobody holds authoring, so every function here takes nothing and gives nothing back.
//! Call sites never test the mode themselves.

use super::outside::refuse_second_outside;
use crate::plan_server::authoring::Take;
use crate::plan_server::chat::release::give_back;
use crate::plan_server::context::PlanContext;
use crate::plan_server::ids::ConnCtx;
use crate::plan_session::bridge::Bridge;

/// Check that `conn`'s browser may act and take authoring when free and `take` allows it; true
/// when this call took it. `outside` is the bridge of a start that is no room: it is refused while
/// another session outside a feature is live, before anything is taken.
pub(crate) fn take_authoring(
    ctx: &PlanContext,
    conn: &ConnCtx,
    take: Take,
    outside: Option<&Bridge>,
) -> Result<bool, String> {
    if ctx.is_hosted() {
        return Ok(false);
    }
    if let Some(bridge) = outside {
        refuse_second_outside(ctx, bridge)?;
    }
    let held = ctx.authoring().is_holder(&conn.browser);
    ctx.require_authoring(&conn.browser, take)
        .map_err(|refusal| ctx.refusal_message(&refusal))?;
    Ok(take == Take::TakeIfFree && !held)
}

/// Run `launch` for a start that is no room: refused while Claude may not run (a restarting or
/// read-only hosted planner, a running pressure run), then with authoring taken for it. A failed
/// launch gives back what this call took. The caller holds `ChatState::starting`.
pub(in crate::plan_server) fn start_outside<T>(
    ctx: &PlanContext,
    conn: &ConnCtx,
    bridge: &Bridge,
    launch: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    ctx.refuse_claude().map_err(str::to_owned)?;
    let took = take_authoring(ctx, conn, Take::TakeIfFree, Some(bridge))?;
    let started = launch();
    if started.is_err() {
        give_back(ctx, conn, bridge, took);
    }
    started
}
