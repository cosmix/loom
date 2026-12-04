//! Hosted WebSocket delivery and identity lease expiry.

use std::time::Instant;

use super::identity::PersonId;
use crate::plan_server::context::PlanContext;
use crate::plan_server::wire::message::PlanMessage;

pub fn to_person(ctx: &PlanContext, id: &PersonId, msg: &PlanMessage) {
    ctx.hub().send_to_person(id, msg);
}

/// Every signed-in connection can see a feature while it exists in the checkout.
pub fn to_members(ctx: &PlanContext, feature: &str, msg: &PlanMessage) {
    if !ctx.is_hosted() || !ctx.project().tree.feature_names().contains(feature) {
        return;
    }
    for conn in ctx.hub().signed_in_connections() {
        ctx.hub().send_to_conn(conn, msg);
    }
}

pub fn close_stale(ctx: &PlanContext, now: Instant) {
    let Some(hosted) = ctx.hosted() else { return };
    if hosted.config.provider.is_some() {
        hosted.leases.for_each_expired(now, |person, browser| {
            ctx.hub().close_person_browser(person, browser);
        });
    }
}
