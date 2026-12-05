//! Hosted frame scoping can read records. Keep those reads off the bridge flush thread.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Weak};
use std::time::Duration;

use anyhow::{Context, Result};

use super::{background, session_event, team};
use crate::plan_server::{context::PlanContext, wire::chat::ChatFrame, wire::message::PlanMessage};
use crate::plan_session::bridge::{Bridge, BridgeEvent};
use crate::plan_session::model::ChatDelta;

enum Work {
    Delta(String, Box<ChatDelta>),
    Event(BridgeEvent),
}

pub(super) fn install(ctx: &Arc<PlanContext>, bridge: &Arc<Bridge>) -> Result<()> {
    let (send, receive) = mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let stopping = stop.clone();
    let weak = Arc::downgrade(ctx);
    let handle = std::thread::Builder::new()
        .name("loom-chat-publisher".into())
        .spawn(move || run(weak, receive, stopping, publish))
        .context("start hosted chat publisher")?;
    ctx.own_worker("hosted chat publisher", handle, Some(stop));

    let events = send.clone();
    bridge.subscribe(Box::new(move |event| {
        if matches!(
            event,
            BridgeEvent::Team { .. } | BridgeEvent::Ended { .. } | BridgeEvent::Background { .. }
        ) {
            let _ = events.send(Work::Event(event.clone()));
        }
    }));
    let weak = Arc::downgrade(ctx);
    bridge.subscribe_chat_sessions(Box::new(move |id, change| {
        let Some(ctx) = weak.upgrade() else { return };
        // Commands need the current owner as soon as the bridge returns.
        if let ChatDelta::Session { session } = change {
            ctx.services().chat_state().chat_published(session);
        }
        if super::rooms::room_for_session(&ctx, id).is_none() {
            let _ = send.send(Work::Delta(id.into(), Box::new(change.clone())));
        }
    }));
    Ok(())
}

fn run(
    weak: Weak<PlanContext>,
    receive: mpsc::Receiver<Work>,
    stop: Arc<AtomicBool>,
    mut publish: impl FnMut(&Arc<PlanContext>, Work),
) {
    loop {
        let next = receive.recv_timeout(Duration::from_millis(100));
        let Some(ctx) = weak.upgrade() else { break };
        match next {
            Ok(work) => {
                if catch_unwind(AssertUnwindSafe(|| publish(&ctx, work))).is_err() {
                    tracing::warn!("hosted chat publisher panicked while publishing a frame");
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) if stop.load(Ordering::Acquire) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
}

fn publish(ctx: &Arc<PlanContext>, work: Work) {
    match work {
        Work::Delta(id, delta) => {
            let state = ctx.services().chat_state();
            let frame = ChatFrame::Session {
                session_id: id.clone(),
                delta: (*delta).clone(),
            };
            ctx.hub().broadcast(&PlanMessage::Chat(Box::new(frame)));
            team::observe_kickoff(ctx, state, Some(&id), &delta);
        }
        Work::Event(event) => {
            if let Some(bridge) = ctx.services().bridge() {
                session_event(ctx, &bridge, &event);
            }
            background::hosted_event(ctx, &event);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[serial_test::serial]
    fn test_publish_continues_after_one_message_panics() {
        let f = super::super::tests::Fixture::new(false);
        let (send, receive) = mpsc::channel();
        for id in ["first", "next"] {
            send.send(Work::Delta(id.into(), Box::new(ChatDelta::Cleared)))
                .unwrap();
        }
        drop(send);
        let mut published = Vec::new();
        run(
            Arc::downgrade(&f.ctx),
            receive,
            Arc::default(),
            |_, work| {
                let Work::Delta(id, _) = work else {
                    unreachable!()
                };
                if id == "first" {
                    panic!("scripted publishing failure");
                }
                published.push(id);
            },
        );
        assert_eq!(published, ["next"]);
    }
}
