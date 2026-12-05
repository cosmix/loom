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
