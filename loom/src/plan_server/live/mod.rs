//! Live documents exist only in memory and are rebuilt from their files when reopened.

pub mod author;
pub mod disk;
pub mod docs;
pub mod frame;
#[cfg(test)]
mod frame_tests;
pub mod merge;
mod presence;
pub mod text;
pub(crate) mod versions;
mod write;

mod role_drop;
mod routes;
pub(super) use routes::routes;
#[cfg(test)]
mod server_contract_tests;
#[cfg(test)]
mod tests;

use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use super::context::PlanContext;
use super::hosted::membership::{self, levels};
use super::ids::ConnCtx;
use super::shutdown::ShutdownStep;
use super::wire::live::LiveCommand;
use super::wire::live_writing::WritingCommand;
use docs::{LiveDocs, LiveEvents, Peer, WriteReason};
pub(crate) use presence::colours::name_key;
pub(super) use presence::{dispatch_presence, profile_changed};
use presence::{install_presence, PresenceRegistry};
use versions::Versions;

pub struct Live {
    pub docs: Arc<LiveDocs>,
    pub events: Arc<LiveEvents>,
    pub presence: OnceLock<Arc<PresenceRegistry>>,
    pub versions: OnceLock<Arc<Versions>>,
    // Serialize presence sends with feature changes and anchor announcements.
    presence_delivery: Mutex<()>,
    drafts: disk::receipts::DraftLocks,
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
        presence: OnceLock::new(),
        versions: OnceLock::new(),
        presence_delivery: Mutex::new(()),
        drafts: Default::default(),
    });
    if !ctx.services().set_live(live.clone()) {
        return;
    }
    if let Some(registry) = install_presence(ctx, &live) {
        live.docs
            .set_colour_source(Arc::new(move |feature, person| {
                registry.colour_of(feature, person)
            }));
    }
    disk::receipts::prune(ctx);
    let merger = disk::install_disk_merger(ctx, &live);
    if let Some((writer, start)) = write::spawn_writer(ctx, &live, merger) {
        live.docs.set_writer(writer);
        ctx.shutdown().register_step(
            ShutdownStep::WritePendingText,
            write::shutdown_hook(&live.docs),
        );
        let _ = start.send(());
    }
    versions::spawn_version_triggers(ctx, &live); // The worker runs reindex_refs() first.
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

pub(super) fn dispatch_writing(ctx: &PlanContext, conn: &ConnCtx, cmd: WritingCommand) {
    let Some(live) = ctx.services().live() else {
        return;
    };
    let WritingCommand::WriteNow { path } = cmd;
    let path = Path::new(&path);
    if live
        .docs
        .subscribers(path)
        .iter()
        .any(|(id, _)| *id == conn.id)
    {
        let _ = live.docs.write_now(path, WriteReason::CtrlS);
    }
}

pub fn on_binary(ctx: &Arc<PlanContext>, conn: &ConnCtx, bytes: &[u8]) {
    use frame::Kind;
    let Some((kind, channel, payload)) = frame::decode(bytes) else {
        return;
    };
    if matches!(kind, Kind::Pointer | Kind::View) {
        if channel == 0 {
            presence::on_binary(ctx, conn, kind, payload);
        }
        return;
    }
    let (Some(live), Some(peer)) = (ctx.services().live(), peer(conn)) else {
        return;
    };
    live.docs.frame(&peer, bytes);
}
