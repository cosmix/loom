//! Per-session chat frames: queue text and the holder's name as each browser may see them.

use std::sync::Arc;

use super::{drafts, hosted_publish, returned, session_access, team, ChatState};
use crate::plan_server::collab::rooms;
use crate::plan_server::context::PlanContext;
use crate::plan_server::ids::BrowserId;
use crate::plan_server::wire::chat::ChatFrame;
use crate::plan_server::wire::message::PlanMessage;
use crate::plan_session::bridge::Bridge;
use crate::plan_session::model::{ChatDelta, ChatSnapshot, QueuedMessage, SessionView};

pub(super) fn subscribe(ctx: &Arc<PlanContext>, bridge: &Arc<Bridge>) -> anyhow::Result<()> {
    hosted_publish::install(ctx, bridge)
}

/// Send one session's change. In solo mode, queued texts reach only the holder's tabs.
pub(super) fn delta(ctx: &PlanContext, state: &ChatState, session: &str, delta: &ChatDelta) {
    if ctx.is_hosted() {
        ctx.hub().broadcast(&delta_message(session, delta.clone()));
    } else {
        solo_delta(ctx, session, delta);
    }
    team::observe_kickoff(ctx, state, Some(session), delta);
}

fn solo_delta(ctx: &PlanContext, session: &str, delta: &ChatDelta) {
    let hub = ctx.hub();
    match delta {
        ChatDelta::Queue { queue } => {
            let queue = blanked(queue.clone());
            let hidden = delta_message(session, ChatDelta::Queue { queue });
            match ctx.authoring().holder_browser() {
                Some(holder) => {
                    hub.send_to_others(&holder, &hidden);
                    let full = delta_message(session, delta.clone());
                    hub.send_to_holder(Some(&holder), &full);
                }
                None => hub.broadcast(&hidden),
            }
        }
        ChatDelta::Session { session: view } => {
            let view = with_holder(ctx, view.clone());
            let delta = ChatDelta::Session { session: view };
            hub.broadcast(&delta_message(session, delta));
        }
        other => hub.broadcast(&delta_message(session, other.clone())),
    }
}

fn blanked(queue: Vec<QueuedMessage>) -> Vec<QueuedMessage> {
    let hidden = queue.into_iter().map(|queued| QueuedMessage {
        text: None,
        ..queued
    });
    hidden.collect()
}

/// The bridge leaves the holder out of the view; it comes from authoring and presence.
pub(super) fn with_holder(ctx: &PlanContext, mut session: SessionView) -> SessionView {
    let holder = ctx.authoring().view(ctx.presence()).holder;
    session.holder = holder.as_ref().map(|holder| holder.name.clone());
    session.away_until = holder.and_then(|holder| holder.frees_at);
    session
}

pub(super) fn delta_message(session: &str, delta: ChatDelta) -> PlanMessage {
    PlanMessage::Chat(Box::new(ChatFrame::Session {
        session_id: session.to_owned(),
        delta,
    }))
}

/// A new tab hears every session that is no room, with queued texts in hosted mode or when its
/// browser holds authoring.
pub(super) fn open_snapshots(ctx: &Arc<PlanContext>, bridge: &Arc<Bridge>, state: &Arc<ChatState>) {
    settle_returned(ctx, state);
    let (weak, bridge, state) = (Arc::downgrade(ctx), Arc::clone(bridge), Arc::clone(state));
    ctx.hub().on_open(Box::new(move |conn| {
        let Some(ctx) = weak.upgrade() else {
            return Vec::new();
        };
        let mut messages = session_snapshots(&ctx, &bridge, &conn.browser);
        messages.extend(team::snapshots(&state));
        messages.push(drafts::snapshot(&ctx, &state));
        messages.extend(returned::on_open(&ctx, &state, conn));
        messages
    }));
}

/// Settle what a tab's opening frames claimed: sent once they are written, free again when the
/// tab closes first.
fn settle_returned(ctx: &Arc<PlanContext>, state: &Arc<ChatState>) {
    let (weak, held) = (Arc::downgrade(ctx), Arc::clone(state));
    ctx.hub().on_opened(Box::new(move |conn| {
        if let Some(ctx) = weak.upgrade() {
            returned::opened(&ctx, &held, conn);
        }
    }));
    let (weak, held) = (Arc::downgrade(ctx), Arc::clone(state));
    ctx.hub().on_close(Box::new(move |conn| {
        if let Some(ctx) = weak.upgrade() {
            returned::release(&ctx, &held, conn);
        }
    }));
}

fn session_snapshots(ctx: &PlanContext, bridge: &Bridge, browser: &BrowserId) -> Vec<PlanMessage> {
    let holder = ctx.acts_as_holder(browser);
    bridge
        .sessions()
        .into_iter()
        .filter(|(id, _, _)| {
            (!ctx.is_hosted() || session_access(ctx, id).is_some())
                && rooms::room_for_session(ctx, id).is_none()
        })
        .filter_map(|(id, _, _)| {
            let mut snapshot = bridge.chat_snapshot_of(&id)?;
            if !ctx.is_hosted() {
                snapshot = solo_snapshot(ctx, snapshot, holder);
            }
            Some(PlanMessage::Chat(Box::new(ChatFrame::SessionSnapshot {
                snapshot: Box::new(snapshot),
                session_id: id,
            })))
        })
        .collect()
}

fn solo_snapshot(ctx: &PlanContext, mut snapshot: ChatSnapshot, holder: bool) -> ChatSnapshot {
    snapshot.session = snapshot.session.map(|view| with_holder(ctx, view));
    if !holder {
        snapshot.queue = blanked(snapshot.queue);
    }
    snapshot
}
