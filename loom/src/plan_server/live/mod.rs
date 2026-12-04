//! Live documents exist only in memory and are rebuilt from their files when reopened.

pub mod author;
pub mod docs;
pub mod frame;
#[cfg(test)]
mod frame_tests;
pub mod merge;
pub mod text;

mod role_drop;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use super::context::PlanContext;
use super::hosted::membership::{self, levels};
use super::ids::ConnCtx;
use super::wire::live::LiveCommand;
use docs::{LiveDocs, LiveEvents, Peer};

pub struct Live {
    pub docs: Arc<LiveDocs>,
    pub events: Arc<LiveEvents>,
}

pub fn install(ctx: &Arc<PlanContext>) {
    if !ctx.is_hosted() {
        return;
    }
    install_live_docs(ctx);
}

fn install_live_docs(ctx: &Arc<PlanContext>) {
    let events = Arc::new(LiveEvents::default());
    let docs = Arc::new(LiveDocs::new(ctx, events.clone()));
    let live = Arc::new(Live {
        docs: docs.clone(),
        events,
    });
    if !ctx.services().set_live(live) {
        return;
    }
    ctx.hub()
        .on_close(Box::new(move |conn| docs.connection_gone(conn.id)));
    let changes = role_drop::worker(ctx);
    let level_changes = changes.clone();
    membership::on_change(
        ctx,
        Box::new(move |_, change| {
            let _ = changes.send(role_drop::Change::Membership(change.clone()));
        }),
    );
    levels::on_level_change(
        ctx,
        Box::new(move |_, change| {
            let _ = level_changes.send(role_drop::Change::Level(change.person.clone()));
        }),
    );
}

fn peer(conn: &ConnCtx) -> Option<Peer> {
    Some(Peer {
        conn: conn.id,
        person: conn.person.as_ref()?.id.clone(),
    })
}

pub(super) fn dispatch(ctx: &PlanContext, conn: &ConnCtx, cmd: LiveCommand) {
    let (Some(live), Some(peer)) = (ctx.services().live(), peer(conn)) else {
        return;
    };
    match cmd {
        LiveCommand::Open { path } => {
            let _ = live.docs.open(&peer, &path);
        }
        LiveCommand::Close { channel } => live.docs.close(&peer, channel),
    }
}

pub fn on_binary(ctx: &Arc<PlanContext>, conn: &ConnCtx, bytes: &[u8]) {
    let (Some(live), Some(peer)) = (ctx.services().live(), peer(conn)) else {
        return;
    };
    live.docs.frame(&peer, bytes);
}
