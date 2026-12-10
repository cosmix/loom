//! Commands on a session that is no room, named by its id.
use super::dispatch::{bridge, Control, Outcome, CLOSING, NO_CHAT, ROOM_COMPOSER};
use super::fetch_cmd;
use crate::plan_server::collab::rooms::room_for_session;
use crate::plan_server::{authoring::Take, context::PlanContext, ids::ConnCtx};
use crate::plan_session::{
    bridge::{Bridge, BridgeError, EndCause, EndMode},
    input::sanitize,
};

pub(super) fn session_control(
    ctx: &PlanContext,
    conn: &ConnCtx,
    session: &str,
    control: Control,
) -> Outcome {
    match control {
        Control::Withdraw { queue_id } => on_session(ctx, conn, session, CLOSING, |bridge, id| {
            bridge.withdraw(id, &queue_id).map(|()| Vec::new())
        }),
        Control::Permission {
            request_id,
            allow,
            note,
        } => permission(ctx, conn, session, &request_id, (allow, note)),
        Control::AllowSessionFetches { request_id } => {
            fetch_cmd::allow_session(ctx, conn, session, &request_id)
        }
        Control::AllowFetchHost { request_id } => {
            fetch_cmd::allow_host(ctx, conn, session, &request_id)
        }
        Control::AskFetchesAgain => fetch_cmd::ask_again(ctx, conn, session),
        Control::Interrupt => on_session(ctx, conn, session, "no turn is running", |bridge, id| {
            bridge.interrupt(id)
        }),
        Control::End => on_session(ctx, conn, session, CLOSING, |bridge, id| {
            bridge.end(id, EndMode::FinalWrite, EndCause::Holder)
        }),
    }
}

fn permission(
    ctx: &PlanContext,
    conn: &ConnCtx,
    session: &str,
    request_id: &str,
    (allow, note): (bool, Option<String>),
) -> Outcome {
    on_session(ctx, conn, session, CLOSING, |bridge, id| {
        let note = note.map(|note| sanitize(&note));
        bridge.answer_permission(id, request_id, allow, note)?;
        Ok(Vec::new())
    })
}

/// A holder-only command on `session`; `not_running` replaces the bridge's `NotRunning` text,
/// which only fits a closing chat. A hosted planner's access check ran before the command.
pub(super) fn on_session(
    ctx: &PlanContext,
    conn: &ConnCtx,
    session: &str,
    not_running: &str,
    command: impl FnOnce(&Bridge, &str) -> Result<Vec<String>, BridgeError>,
) -> Outcome {
    ctx.require_authoring(&conn.browser, Take::HolderOnly)
        .map_err(|refusal| ctx.refusal_message(&refusal))?;
    let bridge = bridge(ctx)?;
    live_session(ctx, session)?;
    command(&bridge, session).map_err(|error| match error {
        BridgeError::NotRunning => not_running.to_owned(),
        other => other.to_string(),
    })
}

pub(super) fn refuse_room(ctx: &PlanContext, session: &str) -> Result<(), String> {
    match room_for_session(ctx, session) {
        Some(_) => Err(ROOM_COMPOSER.to_owned()),
        None => Ok(()),
    }
}

/// `session` is a live session that is no room: never a background session, which no browser
/// operates.
pub(super) fn live_session(ctx: &PlanContext, session: &str) -> Result<(), String> {
    refuse_room(ctx, session)?;
    match super::access::running_ids(ctx)
        .iter()
        .any(|id| id == session)
    {
        true => Ok(()),
        false => Err(NO_CHAT.to_owned()),
    }
}
