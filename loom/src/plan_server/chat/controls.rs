//! Commands acting on the current solo or non-room hosted session.
use super::dispatch::{bridge, remember_holder, Outcome, CLOSING, NO_CHAT};
use super::fetch_cmd;
use crate::plan_server::hosted::access::{denied_text, Action, NOT_FOUND_MESSAGE};
use crate::plan_server::{
    authoring::Take, context::PlanContext, ids::ConnCtx, wire::chat::ChatCommand,
};
use crate::plan_session::{
    bridge::{Bridge, BridgeError, EndCause, EndMode},
    input::sanitize,
};
use std::sync::Arc;

pub(super) fn session_control(ctx: &Arc<PlanContext>, conn: &ConnCtx, cmd: ChatCommand) -> Outcome {
    match cmd {
        ChatCommand::Withdraw {
            chat: None,
            queue_id,
            ..
        } => on_chat(
            ctx,
            conn,
            CLOSING,
            Some((Action::AddressClaude, true)),
            |bridge, id| bridge.withdraw(id, &queue_id).map(|()| Vec::new()),
        ),
        ChatCommand::Permission {
            chat: None,
            request_id,
            allow,
            note,
            ..
        } => permission(ctx, conn, &request_id, allow, note),
        ChatCommand::AllowSessionFetches {
            chat: None,
            request_id,
            ..
        } => fetch_cmd::allow_session(ctx, conn, &request_id),
        ChatCommand::AllowFetchHost { request_id, .. } => {
            fetch_cmd::allow_host(ctx, conn, &request_id)
        }
        ChatCommand::AskFetchesAgain { .. } => fetch_cmd::ask_again(ctx, conn),
        ChatCommand::Interrupt { chat: None, .. } => interrupt(ctx, conn),
        ChatCommand::End { chat: None, .. } => end(ctx, conn),
        _ => Err(super::dispatch::UNAVAILABLE.into()),
    }
}

fn interrupt(ctx: &Arc<PlanContext>, conn: &ConnCtx) -> Outcome {
    on_chat(
        ctx,
        conn,
        "no turn is running",
        Some((Action::StopTurn, false)),
        |bridge, id| bridge.interrupt(id),
    )
}

fn end(ctx: &Arc<PlanContext>, conn: &ConnCtx) -> Outcome {
    on_chat(
        ctx,
        conn,
        CLOSING,
        Some((Action::EndChat, false)),
        |bridge, id| bridge.end(id, EndMode::FinalWrite, EndCause::Holder),
    )
}

fn permission(
    ctx: &Arc<PlanContext>,
    conn: &ConnCtx,
    request_id: &str,
    allow: bool,
    note: Option<String>,
) -> Outcome {
    on_chat(
        ctx,
        conn,
        CLOSING,
        Some((Action::AnswerOwnPrompt, true)),
        |bridge, id| {
            let note = note.map(|note| sanitize(&note));
            bridge.answer_permission(id, request_id, allow, note)?;
            Ok(Vec::new())
        },
    )
}

/// A holder-only command on the running chat; `not_running` replaces the bridge's
/// `NotRunning` text, which only fits a closing chat.
pub(super) fn on_chat(
    ctx: &PlanContext,
    conn: &ConnCtx,
    not_running: &str,
    role: Option<(Action, bool)>,
    command: impl FnOnce(&Bridge, &str) -> Result<Vec<String>, BridgeError>,
) -> Outcome {
    ctx.require_authoring(&conn.browser, Take::HolderOnly)
        .map_err(|refusal| ctx.refusal_message(&refusal))?;
    remember_holder(ctx, conn);
    let bridge = bridge(ctx)?;
    let id = implicit_id(ctx, conn, role)?;
    command(&bridge, &id).map_err(|error| match error {
        BridgeError::NotRunning => not_running.to_owned(),
        other => other.to_string(),
    })
}

pub(super) fn implicit_id(
    ctx: &PlanContext,
    conn: &ConnCtx,
    role: Option<(Action, bool)>,
) -> Result<String, String> {
    let id = if ctx.is_hosted() {
        let person = conn.person.as_deref().ok_or(NOT_FOUND_MESSAGE)?;
        super::SessionAccess::running(ctx, person, role).map_err(|why| denied_text(&why))?
    } else {
        bridge(ctx)?.chat_session_id()
    };
    id.ok_or_else(|| NO_CHAT.to_owned())
}
