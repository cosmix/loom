use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

use super::super::{author::Author, docs::LiveEvent, Live};
use super::{deliver, service, PresenceRegistry};
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::membership;

const WORKER: &str = "loom-plan-live-presence";
const INTERVAL: Duration = Duration::from_millis(100);

/// Returns the registry it installed, for the caller to colour editor cursors with.
pub(in crate::plan_server::live) fn install_presence(
    ctx: &Arc<PlanContext>,
    live: &Arc<Live>,
) -> Option<Arc<PresenceRegistry>> {
    let registry = Arc::new(PresenceRegistry::new(Arc::new(Instant::now)));
    live.presence.set(registry.clone()).ok()?;
    let installed = registry.clone();

    let weak = Arc::downgrade(live);
    let weak_ctx = Arc::downgrade(ctx);
    ctx.hub().on_close(Box::new(move |conn| {
        if let Some(live) = weak.upgrade() {
            let _delivery = service::lock_delivery(&live);
            let gone = registry.leave(conn.id);
            if let Some(ctx) = weak_ctx.upgrade() {
                deliver::send_pointer(ctx.hub(), gone);
            }
        }
    }));

    let (events, receive) = mpsc::channel();
    live.events.subscribe(Box::new(move |event| {
        if let Some(event) = Update::from_event(event) {
            let _ = events.send(event);
        }
    }));
    membership::on_change(
        ctx,
        Box::new(|ctx, change| {
            with_registry(ctx, |registry| registry.membership_changed(&change.feature));
        }),
    );
    membership::levels::on_level_change(
        ctx,
        Box::new(|ctx, change| {
            with_registry(ctx, |registry| registry.level_changed(&change.person));
        }),
    );
    spawn(ctx, receive);
    Some(installed)
}

fn with_registry(ctx: &PlanContext, update: impl FnOnce(&PresenceRegistry)) {
    if let Some(live) = ctx.services().live() {
        let _delivery = service::lock_delivery(&live);
        if let Some(registry) = live.presence.get() {
            update(registry);
        }
    }
}

fn spawn(ctx: &Arc<PlanContext>, receive: mpsc::Receiver<Update>) {
    let weak = Arc::downgrade(ctx);
    let stop = Arc::new(AtomicBool::new(false));
    let stopping = stop.clone();
    let worker = thread::Builder::new().name(WORKER.into()).spawn(move || {
        while !stopping.load(Ordering::Acquire) {
            thread::sleep(INTERVAL);
            let Some(ctx) = weak.upgrade() else { break };
            let Some(live) = ctx.services().live() else {
                break;
            };
            let Some(registry) = live.presence.get() else {
                break;
            };
            for update in receive.try_iter() {
                update.apply(&ctx, registry);
            }
            service::publish(&ctx, &live, registry);
        }
    });
    match worker {
        Ok(handle) => ctx.own_worker(WORKER, handle, Some(stop)),
        Err(error) => tracing::error!(%error, "could not start live presence worker"),
    }
}

// Keep only the event fields presence needs. Merge events can carry entire documents.
enum Update {
    Started {
        turn: String,
        chat: String,
        feature: String,
    },
    Ended(String),
    Edited {
        turn: String,
        path: PathBuf,
    },
}

impl Update {
    fn from_event(event: &LiveEvent) -> Option<Self> {
        match event {
            LiveEvent::TurnStarted {
                turn,
                chat,
                feature: Some(feature),
                ..
            } => Some(Self::Started {
                turn: turn.clone(),
                chat: chat.clone(),
                feature: feature.clone(),
            }),
            LiveEvent::TurnEnded { turn, .. } => Some(Self::Ended(turn.clone())),
            LiveEvent::Merged {
                path,
                author: Author::Claude { turn, .. },
                ..
            } => Some(Self::Edited {
                turn: turn.clone(),
                path: path.clone(),
            }),
            _ => None,
        }
    }

    fn apply(self, ctx: &PlanContext, registry: &PresenceRegistry) {
        match self {
            Self::Started {
                turn,
                chat,
                feature,
            } => {
                let name = chat_name(ctx, &chat);
                registry.claude_turn_started(&turn, &chat, &name, &feature);
            }
            Self::Ended(turn) => registry.claude_turn_ended(&turn),
            Self::Edited { turn, path } => {
                if let Some(path) = path.to_str() {
                    registry.claude_edited(&turn, path);
                }
            }
        }
    }
}

/// The name of the room `chat`, or of the session it is when it is no room.
fn chat_name(ctx: &PlanContext, chat: &str) -> String {
    use crate::plan_server::collab::rooms::records;
    let row = ctx
        .chat_records()
        .and_then(|store| store.read(|db| records::chat(db, chat)).ok().flatten());
    if let Some(row) = row {
        return row.name;
    }
    ctx.services()
        .bridge()
        .and_then(|bridge| bridge.chat_snapshot_of(chat)?.session)
        .map_or_else(|| chat.to_owned(), |session| session.name)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{page, person, FEATURE};
    use super::*;
    use crate::plan_server::{ids::ConnId, live};

    #[test]
    fn test_chat_name_reads_hosted_room_without_session() {
        use crate::plan_server::collab::rooms::records::{insert_chat, NewChat};
        use crate::plan_server::tests::support::{serve_hosted_with, skip};
        if skip("test_chat_name_reads_hosted_room_without_session") {
            return;
        }
        let config = tempfile::tempdir().unwrap();
        let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
        let server = serve_hosted_with("ada", &[]);
        let room = NewChat {
            id: "room-id".into(),
            feature: "alpha".into(),
            plan: None,
            name: "Release planning".into(),
            offer: None,
            started_by: person("ada"),
            started_at: chrono::Utc::now().to_rfc3339(),
            start_client_id: None,
        };
        server
            .ctx
            .hosted()
            .unwrap()
            .records
            .write(|tx| insert_chat(tx, &room))
            .unwrap();
        assert_eq!(chat_name(&server.ctx, &room.id), room.name);
        server.stop().unwrap();
    }

    #[test]
    fn test_chat_name_reads_solo_room_without_session() {
        use crate::plan_server::collab::rooms::local::LOCAL_AUTHOR;
        use crate::plan_server::collab::rooms::records::{insert_chat, NewChat};
        let root = tempfile::tempdir().unwrap();
        let ctx = PlanContext::for_test(root.path());
        crate::planning::runtime::create_runtime_dir(ctx.runtime()).unwrap();
        ctx.open_solo_records().unwrap();
        let room = NewChat {
            id: "room-id".into(),
            feature: "alpha".into(),
            plan: None,
            name: "Release planning".into(),
            offer: None,
            started_by: person(LOCAL_AUTHOR),
            started_at: chrono::Utc::now().to_rfc3339(),
            start_client_id: None,
        };
        let store = ctx.chat_records().unwrap();
        store.write(|tx| insert_chat(tx, &room)).unwrap();
        assert_eq!(chat_name(&ctx, &room.id), room.name);
        assert_eq!(chat_name(&ctx, "no-room"), "no-room");
    }

    #[test]
    fn test_level_change_invalidates_features_with_current_or_grace_visits() {
        let root = tempfile::tempdir().unwrap();
        let ctx = PlanContext::for_test(root.path());
        let events = Arc::new(live::docs::LiveEvents::default());
        let live = Arc::new(live::Live {
            docs: Arc::new(live::docs::LiveDocs::new(&ctx, events.clone())),
            events,
            presence: Default::default(),
            versions: Default::default(),
            presence_delivery: Default::default(),
            drafts: Default::default(),
        });
        assert!(ctx.services().set_live(live.clone()));
        let registry = install_presence(&ctx, &live).unwrap();
        ctx.stop_workers().unwrap();
        let ada = person("ada");
        registry.join(ConnId(1), &ada, FEATURE, page());
        registry.join(ConnId(2), &ada, "beta", page());
        registry.leave(ConnId(2));
        registry.join(ConnId(3), &person("bo"), "gamma", page());
        registry.take_dirty();
        let permit = registry.check_relay(ConnId(1), |_| true).unwrap();
        membership::notify_level(
            &ctx,
            &membership::levels::LevelChange {
                person: ada,
                level: None,
                actor: None,
            },
        );
        assert_eq!(registry.take_dirty(), [FEATURE, "beta"]);
        assert!(!registry.permit_current(ConnId(1), &permit));
        assert!(registry.check_relay(ConnId(1), |_| false).is_none());
    }
}
