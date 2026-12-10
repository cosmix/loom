//! A solo planner's chats under its authoring holder: grace expiry and the holder's name.

use std::sync::Arc;

use super::publish;
use crate::plan_server::authoring::{AuthoringEvent, FreeReason};
use crate::plan_server::collab::rooms;
use crate::plan_server::context::PlanContext;
use crate::plan_session::bridge::{Bridge, EndCause, EndMode};
use crate::plan_session::kind::SessionKind;
use crate::plan_session::model::{ChatDelta, SessionState};

pub(super) fn install(ctx: &Arc<PlanContext>, bridge: &Arc<Bridge>) {
    let (weak, bridge) = (Arc::downgrade(ctx), Arc::clone(bridge));
    ctx.authoring().subscribe(Box::new(move |event| {
        let Some(ctx) = weak.upgrade() else {
            return;
        };
        if matches!(
            event,
            AuthoringEvent::Freed {
                reason: FreeReason::GraceExpired
            }
        ) {
            end_abandoned_chats(&bridge);
        }
        // The session view names the holder: every tab hears when that changes.
        publish_holder(&ctx, &bridge);
    }));
}

fn live_sessions(bridge: &Bridge) -> impl Iterator<Item = (String, SessionKind)> {
    bridge
        .sessions()
        .into_iter()
        .filter(|(_, _, state)| !matches!(state, SessionState::Ended | SessionState::Failed))
        .map(|(id, kind, _)| (id, kind))
}

/// Grace expiry ends every authoring session with a final write. A pressure run ends its own
/// sessions and a findings sort is a background session.
fn end_abandoned_chats(bridge: &Bridge) {
    for (id, kind) in live_sessions(bridge) {
        if kind != SessionKind::Authoring {
            continue;
        }
        if let Err(error) = bridge.end(&id, EndMode::FinalWrite, EndCause::GraceExpired) {
            tracing::debug!(session = %id, %error, "grace expiry did not end the chat");
        }
    }
}

/// A room's view of the holder is the room frames' to carry.
fn publish_holder(ctx: &PlanContext, bridge: &Bridge) {
    for (id, _) in live_sessions(bridge) {
        if rooms::room_for_session(ctx, &id).is_some() {
            continue;
        }
        let view = bridge.chat_snapshot_of(&id).and_then(|chat| chat.session);
        if let Some(view) = view {
            let session = publish::with_holder(ctx, view);
            let delta = ChatDelta::Session { session };
            ctx.hub().broadcast(&publish::delta_message(&id, delta));
        }
    }
}
