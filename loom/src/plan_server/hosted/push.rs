//! Hosted WebSocket delivery and identity lease expiry.

use std::time::Instant;

use super::identity::PersonId;
use crate::plan_server::context::PlanContext;
use crate::plan_server::wire::message::PlanMessage;

pub fn to_person(ctx: &PlanContext, id: &PersonId, msg: &PlanMessage) {
    ctx.hub().send_to_person(id, msg);
}

pub fn close_stale(ctx: &PlanContext, now: Instant) {
    let Some(hosted) = ctx.hosted() else { return };
    if hosted.config.provider.is_some() {
        hosted.leases.for_each_expired(now, |person, browser| {
            ctx.hub().close_person_browser(person, browser);
        });
    }
}
