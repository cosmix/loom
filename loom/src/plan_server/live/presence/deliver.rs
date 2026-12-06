//! Sending what the registry decided, after its lock is released.

use super::super::frame;
use super::moves::{FollowMove, Moved};
use super::replay::Relay;
use super::PresenceRegistry;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::{Action, Target};
use crate::plan_server::ids::ConnId;
use crate::plan_server::wire::live_presence::LivePresenceMessage;
use crate::plan_server::wire::message::PlanMessage;
use crate::plan_server::ws::PlanHub;

pub(super) fn send_anchors(
    hub: &PlanHub,
    conn: ConnId,
    feature: &str,
    anchors: Vec<(u16, String)>,
) {
    let message = LivePresenceMessage::Anchors {
        feature: feature.into(),
        anchors,
    };
    hub.send_to_conn(conn, &PlanMessage::LivePresence(message));
}

/// Tell `conn` the feature-wide anchors it has not seen, before a pointer that names one.
pub(super) fn announce_anchors(
    hub: &PlanHub,
    registry: &PresenceRegistry,
    conn: ConnId,
    feature: &str,
) {
    let (replaced, anchors) = registry.anchor_updates(conn);
    if replaced {
        hub.anchors_changed(conn);
    }
    if !anchors.is_empty() {
        send_anchors(hub, conn, feature, anchors);
    }
}

pub(super) fn send_pointer(hub: &PlanHub, relay: Option<Relay>) {
    if let Some((recipients, stamped)) = relay {
        hub.send_binary_to_conns(&recipients, pointer_frame(&stamped));
    }
}

fn pointer_frame(stamped: &[u8]) -> std::sync::Arc<[u8]> {
    frame::encode(frame::Kind::Pointer, 0, stamped).into()
}

/// Hide the pointer `conn` left behind and replay the pointers on its new page. Returns the
/// follow moves, for [`send_follow_moves`] once the delivery lock is released.
pub(super) fn send_moved(
    hub: &PlanHub,
    registry: &PresenceRegistry,
    conn: ConnId,
    feature: &str,
    moved: Moved,
) -> Vec<FollowMove> {
    send_pointer(hub, moved.gone);
    if !moved.replay.is_empty() {
        announce_anchors(hub, registry, conn, feature);
        for stamped in &moved.replay {
            hub.send_binary_to_conns(&[conn], pointer_frame(stamped));
        }
    }
    moved.follows
}

/// Move each follower with the person it follows, or end its follow when it may not see the
/// feature that person went to: a follower never learns the name of a feature it cannot see.
pub(super) fn send_follow_moves(ctx: &PlanContext, moves: Vec<FollowMove>) {
    if moves.is_empty() {
        return;
    }
    let access = ctx.access();
    for moved in moves {
        let target = Target::Feature(moved.to_feature.clone());
        let message = if access
            .require_id(&moved.person, &target, Action::SeePresence, false)
            .is_ok()
        {
            LivePresenceMessage::FollowMoved {
                feature: moved.feature,
                target: moved.target.0,
                to_feature: moved.to_feature,
            }
        } else {
            LivePresenceMessage::Follow {
                feature: moved.feature,
                target: None,
            }
        };
        ctx.hub()
            .send_to_conn(moved.follower, &PlanMessage::LivePresence(message));
    }
}
