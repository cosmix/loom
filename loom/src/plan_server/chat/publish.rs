//! Chat delta broadcasts with queue text and session presence.

use std::sync::Arc;

use super::{drafts, hosted_publish, returned, session_access, team, with_holder, ChatState};
use crate::plan_server::collab::rooms;
use crate::plan_server::context::PlanContext;
use crate::plan_server::wire::chat::ChatFrame;
use crate::plan_server::wire::message::PlanMessage;
use crate::plan_session::bridge::Bridge;
use crate::plan_session::model::{ChatDelta, QueuedMessage};

pub(super) fn subscribe(
    ctx: &Arc<PlanContext>,
    bridge: &Arc<Bridge>,
    state: &Arc<ChatState>,
) -> anyhow::Result<()> {
    if ctx.is_hosted() {
        return hosted_publish::install(ctx, bridge);
    }
    let (weak, state) = (Arc::downgrade(ctx), Arc::clone(state));
    let events = Arc::downgrade(bridge);
    bridge.subscribe_chat(Box::new(move |change| {
        if let (Some(ctx), Some(bridge)) = (weak.upgrade(), events.upgrade()) {
            delta(&ctx, &state, &bridge, change);
        }
    }));
    Ok(())
}

/// In solo mode, queued texts reach only the holder's tabs.
pub(super) fn delta(ctx: &PlanContext, state: &ChatState, bridge: &Bridge, delta: &ChatDelta) {
    let hub = ctx.hub();
    match delta {
        ChatDelta::Queue { queue } if !ctx.is_hosted() => {
            let hidden = queue.iter().map(|queued| QueuedMessage {
                text: None,
                ..queued.clone()
            });
            let queue = hidden.collect();
            hub.broadcast(&delta_message(ChatDelta::Queue { queue }));
            hub.send_to_holder(state.holder(ctx).as_ref(), &delta_message(delta.clone()));
        }
        ChatDelta::Session { session } => {
            let session = with_holder(ctx, session.clone());
            hub.broadcast(&delta_message(ChatDelta::Session { session }));
        }
        other => hub.broadcast(&delta_message(other.clone())),
    }
    team::observe_kickoff(ctx, state, bridge.chat_session_id().as_deref(), delta);
}

pub(super) fn delta_message(delta: ChatDelta) -> PlanMessage {
    PlanMessage::Chat(Box::new(ChatFrame::Delta(delta)))
}

/// A new tab sees queued texts in hosted mode or when its browser holds authoring.
pub(super) fn open_snapshots(ctx: &Arc<PlanContext>, bridge: &Arc<Bridge>, state: &Arc<ChatState>) {
    let (weak, bridge, state) = (Arc::downgrade(ctx), Arc::clone(bridge), Arc::clone(state));
    ctx.hub().on_open(Box::new(move |conn| {
        let Some(ctx) = weak.upgrade() else {
            return Vec::new();
        };
        let holder = ctx.acts_as_holder(&conn.browser);
        if holder && !ctx.is_hosted() {
            state.remember_holder(&conn.browser);
        }
        let mut messages = if ctx.is_hosted() {
            bridge
                .sessions()
                .into_iter()
                .filter(|(id, _, _)| {
                    session_access(&ctx, Some(id)).is_some()
                        && rooms::room_for_session(&ctx, id).is_none()
                })
                .filter_map(|(id, _, _)| {
                    Some(ChatFrame::SessionSnapshot {
                        snapshot: Box::new(bridge.chat_snapshot_of(&id)?),
                        session_id: id,
                    })
                })
                .map(|frame| PlanMessage::Chat(Box::new(frame)))
                .collect()
        } else {
            let mut snapshot = bridge.chat_snapshot(holder);
            snapshot.session = snapshot.session.map(|view| with_holder(&ctx, view));
            vec![PlanMessage::Chat(Box::new(ChatFrame::Snapshot(snapshot)))]
        };
        messages.extend(team::snapshots(&state));
        messages.push(drafts::snapshot(&ctx, &state));
        messages.extend(returned::on_open(&ctx, &state, &conn.browser));
        messages
    }));
}
