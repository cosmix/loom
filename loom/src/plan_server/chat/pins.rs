//! Turn pins: the bridge's turn boundaries recorded against the text store to find the files a turn changed.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, Weak};

use super::lock;
use crate::plan_server::context::PlanContext;
use crate::plan_server::files::texts::{TextStore, TurnId};
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::live::docs::{LiveEvent, WriteReason};
use crate::plan_session::bridge::TurnPins;

type Attribution = (String, Option<PersonId>);
type TurnContext = dyn Fn(&str) -> Attribution + Send + Sync;

#[derive(Default)]
struct SessionPins {
    feature: Option<String>,
    active: Option<Attribution>,
}

pub struct TextPins {
    store: Arc<TextStore>,
    ctx: Weak<PlanContext>,
    sessions: Mutex<HashMap<String, SessionPins>>,
    context: Mutex<Arc<TurnContext>>,
}

impl TextPins {
    pub fn new(store: Arc<TextStore>, ctx: Weak<PlanContext>) -> Self {
        Self {
            store,
            ctx,
            sessions: Mutex::default(),
            context: Mutex::new(Arc::new(|session| (session.to_owned(), None))),
        }
    }

    pub fn set_turn_context(&self, context: Box<TurnContext>) {
        *lock(&self.context) = Arc::from(context);
    }

    fn turn_context(&self, session: &str) -> Attribution {
        let context = Arc::clone(&lock(&self.context));
        context(session)
    }

    pub(super) fn forget_session(&self, session: &str) {
        lock(&self.sessions).remove(session);
    }
}

impl TurnPins for TextPins {
    fn before_turn(&self, session: &str, feature: Option<&str>) {
        let Some(live) = self.ctx.upgrade().and_then(|ctx| ctx.services().live()) else {
            return;
        };
        lock(&self.sessions)
            .entry(session.to_owned())
            .or_default()
            .feature = feature.map(str::to_owned);
        if let Some(feature) = feature {
            live.docs.write_feature(feature, WriteReason::BeforeTurn);
        } else {
            live.docs.write_all(WriteReason::BeforeTurn);
        }
    }

    fn begin_turn(&self, turn: &str) {
        self.store.begin_turn(&TurnId(turn.into()));
        if let Some(live) = self.ctx.upgrade().and_then(|ctx| ctx.services().live()) {
            let session = turn.split_once('/').map_or(turn, |(session, _)| session);
            let (chat, asker) = self.turn_context(session);
            let feature = {
                let mut sessions = lock(&self.sessions);
                let pins = sessions.entry(session.to_owned()).or_default();
                pins.active = Some((chat.clone(), asker.clone()));
                pins.feature.clone()
            };
            live.events.emit(LiveEvent::TurnStarted {
                turn: turn.into(),
                chat,
                asker,
                feature,
            });
        }
    }

    fn end_turn(&self, turn: &str) -> Vec<(String, Option<String>)> {
        let Some(ctx) = self.ctx.upgrade() else {
            return Vec::new();
        };
        let project = ctx.project();
        let changes = self
            .store
            .end_turn(&TurnId(turn.into()), ctx.root(), &project);
        let docs_root = project.tree.docs_root.clone();
        if let Some(live) = ctx.services().live() {
            let session = turn.split_once('/').map_or(turn, |(session, _)| session);
            let active = lock(&self.sessions)
                .get_mut(session)
                .and_then(|pins| pins.active.take());
            let (chat, asker) = active.unwrap_or_else(|| self.turn_context(session));
            let paths = changes
                .iter()
                .filter_map(|change| {
                    change
                        .path
                        .strip_prefix(docs_root.path())
                        .ok()
                        .map(Path::to_owned)
                })
                .collect();
            live.events.emit(LiveEvent::TurnEnded {
                turn: turn.into(),
                chat,
                asker,
                paths,
            });
        }
        changes
            .into_iter()
            .map(|change| {
                (
                    change.path.to_string_lossy().into_owned(),
                    change.before_hash,
                )
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    use crate::plan_server::tests::support::{serve_hosted_with, skip};

    fn assert_started(
        events: &mpsc::Receiver<LiveEvent>,
        turn: &str,
        chat: &str,
        asker: Option<PersonId>,
        feature: Option<&str>,
    ) {
        assert_eq!(
            events.try_recv().unwrap(),
            LiveEvent::TurnStarted {
                turn: turn.into(),
                chat: chat.into(),
                asker,
                feature: feature.map(str::to_owned),
            }
        );
    }

    #[test]
    fn test_hosted_turn_events_preserve_attribution_and_doc_paths() {
        if skip("test_hosted_turn_events_preserve_attribution_and_doc_paths") {
            return;
        }
        let server = serve_hosted_with("ada", &[]);
        let pins = server.ctx.services().chat_state().text_pins.get().unwrap();
        let live = server.ctx.services().live().unwrap();
        let (send, events) = mpsc::channel();
        live.events.subscribe(Box::new(move |event| {
            if matches!(
                event,
                LiveEvent::TurnStarted { .. } | LiveEvent::TurnEnded { .. }
            ) {
                send.send(event.clone()).unwrap();
            }
        }));
        pins.begin_turn("first/1");
        assert_started(&events, "first/1", "first", None, None);
        pins.set_turn_context(Box::new(|id| {
            (format!("chat-{id}"), Some(PersonId("ada".into())))
        }));
        pins.before_turn("second", Some("alpha"));
        pins.begin_turn("second/1");
        let asker = Some(PersonId("ada".into()));
        assert_started(
            &events,
            "second/1",
            "chat-second",
            asker.clone(),
            Some("alpha"),
        );
        let path = Path::new("product/alpha/index.md");
        std::fs::write(server.ctx.root().join("doc").join(path), "# Edited\n").unwrap();
        pins.set_turn_context(Box::new(|session| (session.into(), None)));
        pins.end_turn("second/1");
        assert_eq!(
            events.try_recv().unwrap(),
            LiveEvent::TurnEnded {
                turn: "second/1".into(),
                chat: "chat-second".into(),
                asker,
                paths: vec![path.into()],
            }
        );
        let drains = server.ctx.shutdown().begin(|_| {});
        server.stop_when_drained(drains).unwrap();
    }
}
