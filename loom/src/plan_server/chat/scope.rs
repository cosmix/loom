//! Hosted WebSocket scopes for chat frames and session updates.

use super::session_access;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::FrameScope;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::wire::chat::ChatFrame;
use crate::plan_session::model::ChatDelta;

pub(crate) fn chat_scope(ctx: &PlanContext, frame: &ChatFrame) -> FrameScope {
    match frame {
        ChatFrame::Snapshot(view) => view.session.as_ref().map_or(FrameScope::All, |session| {
            session_scope(ctx, Some(&session.id))
        }),
        ChatFrame::Delta(ChatDelta::Cleared) => FrameScope::All,
        // Session deltas precede their stream. Plan 3's concurrent chats must scope by id.
        ChatFrame::Delta(_) => session_scope(ctx, None),
        ChatFrame::Result(_) | ChatFrame::QueueReturned { .. } => FrameScope::Direct,
    }
}

pub(crate) fn session_scope(ctx: &PlanContext, session: Option<&str>) -> FrameScope {
    let Some(session) = session_access(ctx, session) else {
        return person_scope(None);
    };
    session.frame_scope(ctx)
}

pub(in crate::plan_server) fn person_scope(starter: Option<PersonId>) -> FrameScope {
    starter.map_or_else(|| FrameScope::Paths(Vec::new()), FrameScope::Person)
}
