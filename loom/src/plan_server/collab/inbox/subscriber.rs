//! Serialize inbox recomputation and delivery on one hosted worker.

mod recipients;
mod state;

#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet, VecDeque};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, LazyLock, Mutex, PoisonError, Weak};

use super::super::events::{CollabEvent, CollabEvents, CollabKind};
use anyhow::{Context, Result};

use crate::fs::docs_root::docs_root_for;
use crate::plan_server::background::STOP_POLL;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::Target;
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::hosted::membership::{self, levels::on_level_change, RoleSubject};
use crate::plan_server::live::docs::LiveEvent;
use crate::plan_server::wire::inbox::InboxMessage;

use recipients::Source;
use state::Online;

const NAME: &str = "loom-plan-inbox";
// The idle wait only serves the stop flag and the late live-document subscription: every enqueue
// sends on the work channel and wakes the worker at once, a prompt's push included.
const POLL: std::time::Duration = STOP_POLL;

// Routes have function-pointer handlers. Keep their channel keyed by the context until its
// worker exits. The channel owns no context, and event hooks carry their own senders. A context
// freed and another allocated at its address reuse the key, so each install takes a generation
// and an exiting worker removes only the entry it installed. Revisit when the context has a slot
// for per-feature state, which would carry the sender and drop this map.
static ROUTES: LazyLock<Mutex<HashMap<usize, Route>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static GENERATION: AtomicU64 = AtomicU64::new(0);

struct Route {
    generation: u64,
    send: mpsc::Sender<Work>,
}

struct RouteUpdate {
    person: Arc<Person>,
    seen: Option<InboxMessage>,
}

enum Work {
    Wake,
    Source(Source),
    Subject(PersonId),
    Route(RouteUpdate),
    /// A version was published for a document of this feature.
    Version(String),
}

enum Priority {
    Open(Arc<Person>),
    Close(PersonId),
    Prompt(PersonId),
}

pub fn install(ctx: &Arc<PlanContext>) {
    if !ctx.is_hosted() {
        return;
    }
    let (send, receive) = mpsc::channel();
    let (urgent, priority) = mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let stopping = Arc::clone(&stop);
    let weak = Arc::downgrade(ctx);
    let versions = send.clone();
    let generation = GENERATION.fetch_add(1, Ordering::Relaxed);
    let handle = std::thread::Builder::new()
        .name(NAME.into())
        .spawn(move || {
            run(
                weak,
                generation,
                Some(versions),
                receive,
                priority,
                stopping,
            );
        });
    match handle {
        Ok(handle) => ctx.own_worker(NAME, handle, Some(stop)),
        Err(error) => {
            tracing::error!(%error, "could not start inbox worker");
            return;
        }
    }

    ROUTES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(
            Arc::as_ptr(ctx) as usize,
            Route {
                generation,
                send: send.clone(),
            },
        );
    subscribe(ctx, send, urgent);
}

fn subscribe(ctx: &PlanContext, send: mpsc::Sender<Work>, urgent: mpsc::Sender<Priority>) {
    let events = send.clone();
    let prompts = urgent.clone();
    CollabEvents::of(ctx).subscribe(Box::new(move |_, event: &CollabEvent| match &event.kind {
        CollabKind::PromptOpened { asker, .. } | CollabKind::PromptClosed { asker, .. } => {
            enqueue_priority(&events, &prompts, Priority::Prompt(asker.clone()));
        }
        _ => {
            if let Some(source) = Source::of_event(event) {
                let _ = events.send(Work::Source(source));
            }
        }
    }));

    let roles = send.clone();
    membership::on_change(
        ctx,
        Box::new(move |_, change| {
            if let RoleSubject::Person(subject) = &change.subject {
                let _ = roles.send(Work::Subject(subject.clone()));
            }
        }),
    );
    let levels = send.clone();
    on_level_change(
        ctx,
        Box::new(move |_, change| {
            let _ = levels.send(Work::Subject(change.person.clone()));
        }),
    );

    let opened = send.clone();
    let open_priority = urgent.clone();
    ctx.hub().on_open(Box::new(move |conn| {
        if let Some(person) = &conn.person {
            enqueue_priority(&opened, &open_priority, Priority::Open(person.clone()));
        }
        Vec::new()
    }));
    ctx.hub().on_close(Box::new(move |conn| {
        if let Some(person) = &conn.person {
            enqueue_priority(&send, &urgent, Priority::Close(person.id.clone()));
        }
    }));
}

fn enqueue_priority(send: &mpsc::Sender<Work>, urgent: &mpsc::Sender<Priority>, work: Priority) {
    if urgent.send(work).is_ok() {
        let _ = send.send(Work::Wake);
    }
}

/// Push the person's summary (and a `Changed` for `seen`) once a write that moved it committed.
pub fn after_commit(ctx: &PlanContext, person: Arc<Person>, seen: Option<String>) {
    let sender = ROUTES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&(ctx as *const PlanContext as usize))
        .map(|route| route.send.clone());
    if let Some(sender) = sender {
        let seen = seen.map(|feature| InboxMessage::Changed { feature });
        let _ = sender.send(Work::Route(RouteUpdate { person, seen }));
    }
}

#[derive(Default)]
struct Pending {
    prompts: HashSet<PersonId>,
    people: HashSet<PersonId>,
    sources: HashSet<Source>,
    routes: VecDeque<RouteUpdate>,
    // Features with a newly published version: one push per feature, however many versions.
    features: HashSet<String>,
    resolved: usize,
}

impl Pending {
    fn is_empty(&self) -> bool {
        self.prompts.is_empty()
            && self.people.is_empty()
            && self.sources.is_empty()
            && self.routes.is_empty()
            && self.features.is_empty()
    }

    fn enqueue(&mut self, work: Work) {
        match work {
            Work::Wake => {}
            Work::Subject(person) => {
                self.people.insert(person);
            }
            Work::Source(source) => {
                self.sources.insert(source);
            }
            Work::Route(update) => self.routes.push_back(update),
            Work::Version(feature) => {
                self.features.insert(feature);
            }
        }
    }

    fn prioritize(&mut self, online: &mut Online, work: Priority) {
        match work {
            Priority::Open(person) => {
                let id = person.id.clone();
                online.open(person);
                self.people.insert(id);
            }
            Priority::Close(person) => {
                if online.close(&person) {
                    self.people.remove(&person);
                    self.prompts.remove(&person);
                }
            }
            Priority::Prompt(asker) => {
                self.prompts.insert(asker);
            }
        }
    }

    fn step(&mut self, ctx: &PlanContext, online: &mut Online) -> Result<()> {
        if let Some(asker) = take_one(&mut self.prompts) {
            self.people.remove(&asker);
            online.refresh(ctx, &asker)?;
        } else if let Some(update) = self.routes.pop_front() {
            self.people.remove(&update.person.id);
            online.route(ctx, update)?;
        } else if let Some(feature) = take_one(&mut self.features) {
            online.changed(ctx, &feature);
        } else if (self.resolved < 8 || self.people.is_empty()) && !self.sources.is_empty() {
            if let Some(source) = take_one(&mut self.sources) {
                self.resolved = self.resolved.saturating_add(1);
                let recipients = online
                    .recipients(ctx, &source)
                    .with_context(|| format!("resolve inbox recipients of {source:?}"))?;
                self.people.extend(recipients);
            }
        } else if let Some(person) = take_one(&mut self.people) {
            self.resolved = 0;
            online.refresh(ctx, &person)?;
        }
        Ok(())
    }
}

fn take_one<T: Clone + Eq + std::hash::Hash>(set: &mut HashSet<T>) -> Option<T> {
    let value = set.iter().next()?.clone();
    set.take(&value)
}

/// Live documents install after this worker. The listener only enqueues: subscribers never
/// run SQL on the emitting thread.
fn subscribe_versions(ctx: &PlanContext, versions: &mut Option<mpsc::Sender<Work>>) {
    let Some(live) = ctx.services().live() else {
        return;
    };
    if let Some(send) = versions.take() {
        let root = ctx.root().to_path_buf();
        live.events.subscribe(Box::new(move |event| {
            let LiveEvent::VersionPublished { path } = event else {
                return;
            };
            // The path is relative to the docs root, which is resolved when the event arrives.
            let Ok(docs_root) = docs_root_for(&root) else {
                return;
            };
            if let Target::Feature(feature) =
                Target::of_doc(&docs_root.path().join(path), &docs_root)
            {
                let _ = send.send(Work::Version(feature));
            }
        }));
    }
}

fn run(
    weak: Weak<PlanContext>,
    generation: u64,
    mut versions: Option<mpsc::Sender<Work>>,
    receive: mpsc::Receiver<Work>,
    priority: mpsc::Receiver<Priority>,
    stop: Arc<AtomicBool>,
) {
    let mut pending = Pending::default();
    let mut online = Online::default();
    while !stop.load(Ordering::Acquire) {
        if pending.is_empty() {
            match receive.recv_timeout(POLL) {
                Ok(work) => pending.enqueue(work),
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        }
        if stop.load(Ordering::Acquire) {
            break;
        }
        let Some(ctx) = weak.upgrade() else { break };
        subscribe_versions(&ctx, &mut versions);
        let batch = catch_unwind(AssertUnwindSafe(|| {
            // Bound ordinary intake and return to the prompt queue between SQL/push jobs.
            for work in receive.try_iter().take(64) {
                pending.enqueue(work);
            }
            for work in priority.try_iter() {
                pending.prioritize(&mut online, work);
            }
            pending.step(&ctx, &mut online)
        }));
        match batch {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                tracing::warn!(error = %format!("{error:#}"), "could not refresh inbox")
            }
            Err(_) => tracing::error!("inbox worker batch panicked"),
        }
    }
    let mut routes = ROUTES.lock().unwrap_or_else(PoisonError::into_inner);
    let key = weak.as_ptr() as usize;
    if routes
        .get(&key)
        .is_some_and(|route| route.generation == generation)
    {
        routes.remove(&key);
    }
}
