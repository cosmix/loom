//! A solo planner runs one session that is no room at a time.

use crate::plan_server::collab::rooms::room_for_session;
use crate::plan_server::context::PlanContext;
use crate::plan_session::bridge::Bridge;
use crate::plan_session::kind::SessionKind;
use crate::plan_session::model::SessionState;

const ALREADY_OPEN: &str = "A chat outside a feature is already open. End it first.";

/// Refuse to start a session that is no room while one is live. A feature's chats do not count,
/// and a hosted planner has no limit. The caller holds the start lock.
pub(in crate::plan_server::chat) fn refuse_second_outside(
    ctx: &PlanContext,
    bridge: &Bridge,
) -> Result<(), String> {
    if ctx.is_hosted() {
        return Ok(());
    }
    let open = bridge.sessions().into_iter().any(|(id, kind, state)| {
        kind == SessionKind::Authoring
            && !matches!(state, SessionState::Ended | SessionState::Failed)
            && room_for_session(ctx, &id).is_none()
    });
    match open {
        true => Err(ALREADY_OPEN.to_owned()),
        false => Ok(()),
    }
}
