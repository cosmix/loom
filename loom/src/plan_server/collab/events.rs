use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex, PoisonError};

use anyhow::{Context, Result};
use rusqlite::Transaction;

use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::records::Records;

pub enum CollabKind {
    ChatMessage {
        chat: String,
        message: String,
    },
    RoomChanged {
        chat: String,
    },
    PromptOpened {
        chat: String,
        request: String,
        asker: PersonId,
    },
    PromptClosed {
        chat: String,
        request: String,
        asker: PersonId,
    },
    Comment {
        thread: String,
    },
    Review {
        doc_key: String,
    },
}

pub struct CollabEvent {
    pub feature: String,
    pub actor: Option<PersonId>,
    pub kind: CollabKind,
}

type Subscriber = dyn Fn(&PlanContext, &CollabEvent) + Send + Sync;

#[derive(Default)]
pub struct CollabEvents {
    subscribers: Mutex<Vec<Arc<Subscriber>>>,
}

impl CollabEvents {
    pub fn of(ctx: &PlanContext) -> Arc<CollabEvents> {
        ctx.services().collab_events()
    }

    pub fn subscribe(&self, f: Box<Subscriber>) {
        self.subscribers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Arc::from(f));
    }

    /// Run subscribers on the calling thread, in registration order.
    pub fn emit(&self, ctx: &PlanContext, event: CollabEvent) {
        // Snapshot the list so a subscriber can register another or emit a nested event.
        let subscribers = self
            .subscribers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        for subscriber in subscribers {
            if catch_unwind(AssertUnwindSafe(|| subscriber(ctx, &event))).is_err() {
                tracing::error!("collaboration event subscriber panicked");
            }
        }
    }
}

/// Publish events in order once the write has committed and released the records lock.
pub fn write_then_emit<T>(
    ctx: &PlanContext,
    f: impl FnOnce(&Transaction<'_>) -> Result<(T, Vec<CollabEvent>)>,
) -> Result<T> {
    let records = Records::of(ctx).context("collaboration writes require a hosted planner")?;
    let (value, events) = records.write(f)?;
    if !events.is_empty() {
        let bus = CollabEvents::of(ctx);
        for event in events {
            bus.emit(ctx, event);
        }
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    fn event(kind: CollabKind) -> CollabEvent {
        CollabEvent {
            feature: "alpha".into(),
            actor: None,
            kind,
        }
    }

    /// The subscriber list is snapshotted and released before any subscriber runs, so a
    /// subscriber may register another and emit a nested event without deadlocking.
    #[test]
    fn test_emit_allows_subscribe_and_emit_inside_a_subscriber() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = PlanContext::for_test(dir.path());
        let events = Arc::new(CollabEvents::default());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let (bus, log) = (Arc::clone(&events), Arc::clone(&seen));
        events.subscribe(Box::new(move |ctx, event| {
            let room = matches!(event.kind, CollabKind::RoomChanged { .. });
            log.lock()
                .unwrap()
                .push(if room { "room" } else { "comment" });
            if room {
                let late = Arc::clone(&log);
                bus.subscribe(Box::new(move |_, _| late.lock().unwrap().push("late")));
                bus.emit(ctx, event_of_comment());
            }
        }));
        let (done, finished) = mpsc::channel();
        std::thread::spawn(move || {
            events.emit(&ctx, event(CollabKind::RoomChanged { chat: "c".into() }));
            let _ = done.send(());
        });
        finished
            .recv_timeout(Duration::from_secs(5))
            .expect("a nested subscribe and emit must not deadlock");
        // The late subscriber sees only the nested event: the outer emit used its snapshot.
        assert_eq!(*seen.lock().unwrap(), ["room", "comment", "late"]);
    }

    fn event_of_comment() -> CollabEvent {
        event(CollabKind::Comment { thread: "t".into() })
    }
}
