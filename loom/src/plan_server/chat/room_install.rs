//! Rooms at startup and shutdown: the turn cap, restart recovery and the closing flush.

use std::sync::Arc;
use std::thread;

use super::{lock, room_start};
use crate::plan_server::collab::rooms;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::oplog::{emit, OpEvent};
use crate::plan_server::lifecycle;
use crate::plan_server::shutdown::ShutdownHook;
use crate::plan_session::bridge::Bridge;
use crate::user_config::{self, keys, ConfigValue};

const CAP_KEY: &str = "plan.claude_turns";
const DEFAULT_CAP: u32 = 4;

/// The most Claude turns that run at once. A hosted zero runs as one and is reported to the
/// operations log; a solo planner never passes zero.
pub(super) fn turn_cap(ctx: &PlanContext) -> u32 {
    if let Some(hosted) = ctx.hosted() {
        if hosted.config.claude_turns == 0 {
            emit(&OpEvent::Warning {
                message: "plan.claude_turns is zero; using 1".into(),
            });
        }
        return hosted.config.claude_turns;
    }
    let value = keys::spec(CAP_KEY).and_then(|spec| user_config::load_strict(ctx.root(), spec));
    match value {
        Ok(ConfigValue::Number(cap)) if cap > 0 => cap,
        Ok(_) => DEFAULT_CAP,
        Err(error) => {
            tracing::warn!(%error, "could not read {CAP_KEY}; using {DEFAULT_CAP}");
            DEFAULT_CAP
        }
    }
}

/// Recover the rooms and install their worker. Only a context that never opened a store has none.
pub(super) fn install(ctx: &Arc<PlanContext>, bridge: &Arc<Bridge>) -> anyhow::Result<()> {
    let Some(store) = ctx.chat_records() else {
        return Ok(());
    };
    let now = chrono::Utc::now().to_rfc3339();
    let recovered = store.write(|tx| rooms::restart::recover(tx, &now))?;
    let state = ctx.services().chat_state();
    *lock(&state.recovered_rooms) = recovered.sessions.iter().cloned().collect();
    bridge.skip_closing_write(recovered.sessions);
    let start: rooms::RoomStart = room_start::request;
    rooms::install(ctx, bridge, start)?;
    if let Some(pins) = state.text_pins.get() {
        let weak = Arc::downgrade(ctx);
        pins.set_turn_context(Box::new(move |id| {
            weak.upgrade()
                .and_then(|ctx| rooms::turn_context(&ctx, id))
                .unwrap_or_else(|| (id.to_owned(), None))
        }));
    }
    Ok(())
}

pub(super) fn install_shutdown(ctx: &Arc<PlanContext>, bridge: &Arc<Bridge>) {
    let (drain, abort) = (Arc::clone(bridge), Arc::clone(bridge));
    let weak = Arc::downgrade(ctx);
    ctx.shutdown().register(ShutdownHook {
        name: "chat sessions",
        drain: Box::new(move || {
            drain.drain();
            let rooms_installed = weak.upgrade().filter(|ctx| ctx.chat_records().is_some());
            if let Some(ctx) = rooms_installed {
                if let Err(error) = rooms::flush(&ctx) {
                    tracing::warn!(%error, "could not finish room updates during shutdown");
                }
            }
        }),
        abort: Box::new(move || abort.abort()),
    });
}

/// Recovery runs before the first chat can start (the bridge refuses starts until it ends).
pub(super) fn spawn_recovery(ctx: &PlanContext, bridge: &Arc<Bridge>) {
    let bridge = Arc::clone(bridge);
    let spawned = thread::Builder::new()
        .name("loom-plan-recover".into())
        .spawn(move || {
            for (id, socket, why) in bridge.recover().left_alone {
                let (id, socket) = (lifecycle::safe(&id), lifecycle::safe(&socket));
                let why = lifecycle::safe(&why);
                lifecycle::line(&format!("left alone: session {id}, socket {socket}: {why}"));
            }
        });
    match spawned {
        Ok(worker) => ctx.own_worker("chat recovery", worker, None),
        Err(error) => {
            tracing::warn!("chats stay unavailable: session recovery could not start: {error}")
        }
    }
}
