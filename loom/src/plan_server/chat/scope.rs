//! Hosted WebSocket scopes for chat frames and session updates.

use super::session_access;
use crate::plan_server::collab::rooms::records;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::FrameScope;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::wire::chat::{ChatFrame, RoomFrame};

pub(crate) fn chat_scope(ctx: &PlanContext, frame: &ChatFrame) -> FrameScope {
    match frame {
        ChatFrame::Session { session_id, .. } | ChatFrame::SessionSnapshot { session_id, .. } => {
            session_scope(ctx, session_id)
        }
        ChatFrame::Room(room) => room_scope(ctx, room),
        ChatFrame::Result(_) | ChatFrame::QueueReturned { .. } => FrameScope::Direct,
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
    let store = ctx.chat_records()?;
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

pub(crate) fn session_scope(ctx: &PlanContext, session: &str) -> FrameScope {
    session_access(ctx, session).map_or_else(
        || FrameScope::Paths(Vec::new()),
        |access| access.frame_scope(ctx),
    )
}

pub(in crate::plan_server) fn person_scope(starter: Option<PersonId>) -> FrameScope {
    starter.map_or_else(|| FrameScope::Paths(Vec::new()), FrameScope::Person)
}
