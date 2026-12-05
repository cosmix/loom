//! Hosted WebSocket scopes for chat frames and session updates.

use super::session_access;
use crate::plan_server::collab::rooms::records;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::FrameScope;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::records::Records;
use crate::plan_server::wire::chat::{ChatFrame, RoomFrame};
use crate::plan_session::model::ChatDelta;

pub(crate) fn chat_scope(ctx: &PlanContext, frame: &ChatFrame) -> FrameScope {
    match frame {
        ChatFrame::Session { session_id, .. } | ChatFrame::SessionSnapshot { session_id, .. } => {
            session_scope(ctx, Some(session_id))
        }
        ChatFrame::Room(room) => room_scope(ctx, room),
        ChatFrame::Snapshot(view) => match &view.session {
            Some(session) => session_scope(ctx, Some(&session.id)),
            // Legacy snapshots filter their previous chat separately for each viewer.
            None if view.previous.is_some() => FrameScope::All,
            None => FrameScope::Direct,
        },
        ChatFrame::Delta(ChatDelta::Cleared) => FrameScope::All,
        ChatFrame::Delta(ChatDelta::Session { session }) => session_scope(ctx, Some(&session.id)),
        ChatFrame::Delta(_) | ChatFrame::Result(_) | ChatFrame::QueueReturned { .. } => {
            FrameScope::Direct
        }
    }
}

fn room_scope(ctx: &PlanContext, room: &RoomFrame) -> FrameScope {
    use RoomFrame::*;
    let id = match room {
        List { feature, .. } => return FrameScope::Feature(feature.clone()),
        Snapshot(snapshot) => &snapshot.chat.id,
        Message(message) => &message.chat,
        Prompt(prompt) => &prompt.chat,
        MessageState { chat, .. }
        | Accepted { chat, .. }
        | NotSent { chat, .. }
        | Queue { chat, .. }
        | People { chat, .. }
        | Typing { chat, .. }
        | Turn { chat, .. }
        | Stopped { chat, .. }
        | Ended { chat, .. }
        | Returned { chat, .. } => chat,
    };
    room_feature(ctx, id).map_or_else(|| FrameScope::Paths(Vec::new()), FrameScope::Feature)
}

/// Every room frame's scope needs this, so a resolved chat's feature is kept in memory:
/// streaming deltas must not read the records store once per frame.
pub(crate) fn room_feature(ctx: &PlanContext, id: &str) -> Option<String> {
    let rooms = &ctx.services().chat_state().rooms;
    if let Some(feature) = rooms.known_feature(id) {
        return Some(feature);
    }
    let store = Records::of(ctx)?;
    match store.read(|db| records::chat(db, id)) {
        Ok(row) => row.map(|chat| {
            rooms.remember_feature(id, &chat.feature);
            chat.feature
        }),
        Err(error) => {
            tracing::warn!(%error, "could not resolve chat feature");
            None
        }
    }
}

pub(crate) fn session_scope(ctx: &PlanContext, session: Option<&str>) -> FrameScope {
    session
        .and_then(|id| session_access(ctx, Some(id)))
        .map_or_else(
            || FrameScope::Paths(Vec::new()),
            |access| access.frame_scope(ctx),
        )
}

pub(in crate::plan_server) fn person_scope(starter: Option<PersonId>) -> FrameScope {
    starter.map_or_else(|| FrameScope::Paths(Vec::new()), FrameScope::Person)
}
