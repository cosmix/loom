#[path = "trigger_turns.rs"]
mod turns;

use super::*;
use crate::plan_server::live::docs::{LiveEvent, LiveEvents, WriteReason};
use crate::plan_server::live::Live;
use crate::plan_server::records;
use crate::plan_server::shutdown::{ShutdownHook, ShutdownStep};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::SystemTime;

/// How long the worker waits for a request before it checks its stop flag.
const STOP_POLL: Duration = Duration::from_millis(100);
/// The longest a feature deletion waits for its versions to be deleted.
const DELETION_WAIT: Duration = Duration::from_secs(30);

pub(super) type Request = Box<dyn FnOnce(&Versions) -> Result<()> + Send>;
type Sender = mpsc::Sender<Request>;
type CapturedText<'a> = (&'a Arc<str>, &'a [AuthorSpan]);

pub(super) struct RunningTurn {
    chat: String,
    turn: String,
    feature: String,
}

fn enqueue(tx: &Sender, request: impl FnOnce(&Versions) -> Result<()> + Send + 'static) {
    if tx.send(Box::new(request)).is_err() {
        tracing::warn!("live version worker disconnected");
    }
}

fn run(versions: &Versions, request: Request) {
    match catch_unwind(AssertUnwindSafe(|| request(versions))) {
        Ok(Ok(())) => (),
        Ok(Err(error)) => tracing::warn!("live version request failed: {error:#}"),
        Err(_) => tracing::warn!("live version request panicked"),
    }
}

pub(crate) fn spawn_version_triggers(ctx: &Arc<PlanContext>, live: &Live) {
    let Some(versions) = Versions::hosted(ctx, live.docs.clone()) else {
        return;
    };
    let versions = Arc::new(versions);
    let (tx, rx) = mpsc::channel();
    enqueue(&tx, Versions::reindex_refs);
    let stop = Arc::new(AtomicBool::new(false));
    let worker = Arc::downgrade(&versions);
    let stopping = stop.clone();
    match std::thread::Builder::new()
        .name("loom-plan-versions".into())
        .spawn(move || work(&worker, &rx, &stopping))
    {
        // Stopped after every other worker, the live writer's last loop included, so the
        // versions those workers emit while stopping are made before the process exits.
        Ok(handle) => ctx.own_last_worker("loom-plan-versions", handle, stop),
        Err(error) => {
            tracing::error!("could not start live version worker: {error}");
            return;
        }
    }
    if live.versions.set(versions.clone()).is_err() {
        return;
    }
    versions.subscribe(&live.events, tx.clone());
    let deletion = tx.clone();
    records::on_feature_deleted(
        ctx,
        "live-versions",
        Box::new(move |_, name| {
            let name = name.to_owned();
            let (done, wait) = mpsc::channel();
            enqueue(&deletion, move |v| {
                v.delete_feature(&name)?;
                let _ = done.send(());
                Ok(())
            });
            if wait.recv_timeout(DELETION_WAIT).is_err() {
                tracing::warn!("live feature version cleanup did not complete");
            }
        }),
    );
    ctx.shutdown()
        .register_step(ShutdownStep::FinishTurns, drain_hook(tx));
}

/// Run requests until `stop` is set, then every request already queued.
fn work(versions: &Weak<Versions>, rx: &mpsc::Receiver<Request>, stop: &AtomicBool) {
    loop {
        match rx.recv_timeout(STOP_POLL) {
            Ok(request) => {
                let Some(v) = versions.upgrade() else { return };
                run(&v, request);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => (),
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
        if stop.load(Ordering::Acquire) {
            for request in rx.try_iter() {
                let Some(v) = versions.upgrade() else { return };
                run(&v, request);
            }
            return;
        }
    }
}

fn drain_hook(tx: Sender) -> ShutdownHook {
    // The writer's WritePendingText step precedes FinishTurns. An acknowledgement
    // from the FIFO worker covers every shutdown write already emitted.
    let (done, wait) = mpsc::channel();
    let abort = done.clone();
    ShutdownHook {
        name: "live-versions",
        drain: Box::new(move || {
            enqueue(&tx, move |_| {
                let _ = done.send(());
                Ok(())
            });
            if wait.recv_timeout(Duration::from_secs(8)).is_err() {
                tracing::warn!("live version shutdown drain timed out");
            }
        }),
        abort: Box::new(move || {
            let _ = abort.send(());
        }),
    }
}

fn edit(cause: EditCause) -> VersionKind {
    VersionKind::Edit { cause }
}

/// The writer's two-second pause write is a checkpoint inside the burst: a burst ends when
/// the version pause passes with no edit (`publish::burst_group`), at last close, or at
/// shutdown.
fn write_kind(reason: &WriteReason) -> VersionKind {
    edit(match reason {
        WriteReason::Shutdown => EditCause::Pause,
        WriteReason::LastClose => EditCause::LastClose,
        _ => EditCause::Interval,
    })
}

fn merge_kind(author: &Author) -> VersionKind {
    match author {
        Author::Claude { turn, chat, asker } => VersionKind::ClaudeTurn {
            turn: turn.clone(),
            chat: chat.clone(),
            asker: asker.clone(),
        },
        _ => VersionKind::RepositoryChange,
    }
}

impl Versions {
    fn subscribe(self: &Arc<Self>, events: &LiveEvents, tx: Sender) {
        let weak = Arc::downgrade(self);
        events.subscribe(Box::new(move |event| {
            let Some(v) = weak.upgrade() else { return };
            let Some(docs) = v.docs.as_deref() else {
                return tracing::warn!("live version trigger has no documents");
            };
            v.capture(event, &tx, docs);
        }));
    }

    #[cfg(test)]
    pub fn for_tests_with(
        root: &Path,
        db: Arc<Records>,
        events: &LiveEvents,
        docs: &Arc<LiveDocs>,
    ) -> Arc<Self> {
        let v = Arc::new(Self::new(
            root,
            db,
            Some(docs.clone()),
            Duration::from_secs(45),
        ));
        let (tx, rx) = mpsc::channel();
        enqueue(&tx, Self::reindex_refs);
        *v.queue.lock().unwrap() = Some(rx);
        v.subscribe(events, tx);
        v
    }

    #[cfg(test)]
    pub fn drain_for_tests(&self) {
        let queue = self.queue.lock().unwrap();
        if let Some(rx) = queue.as_ref() {
            for request in rx.try_iter() {
                run(self, request);
            }
        }
    }

    fn capture(&self, event: &LiveEvent, tx: &Sender, docs: &LiveDocs) {
        use LiveEvent::*;
        let at = SystemTime::now();
        let (path, content, kind) = match event {
            VersionPublished { .. } => return,
            Written {
                path,
                text,
                spans,
                reason,
            } => (path, (text, spans.as_slice()), write_kind(reason)),
            BeforeMerge { path, text, spans } => {
                (path, (text, spans.as_slice()), edit(EditCause::BeforeMerge))
            }
            Merged {
                path,
                text,
                spans,
                author,
            } => (path, (text, spans.as_slice()), merge_kind(author)),
            Removed {
                path,
                last_text,
                spans,
            } => (
                path,
                (last_text, spans.as_slice()),
                edit(EditCause::Removed),
            ),
            Moved { from, to } => {
                let (from, to) = (from.clone(), to.clone());
                return enqueue(tx, move |v| v.move_path(&from, &to));
            }
            TurnStarted {
                turn,
                chat,
                feature,
                ..
            } => return self.start_turn(tx, at, turn, chat, feature.as_deref(), docs),
            TurnEnded {
                turn,
                chat,
                asker,
                paths,
            } => return self.end_turn(tx, at, turn, chat, asker.as_ref(), paths),
        };
        self.queue_document(tx, event, path, content, kind, at);
    }

    fn queue_document(
        &self,
        tx: &Sender,
        event: &LiveEvent,
        path: &Path,
        (text, spans): CapturedText<'_>,
        kind: VersionKind,
        at: SystemTime,
    ) {
        use LiveEvent::*;
        let Some(docs) = self.docs.as_ref() else {
            return tracing::warn!("live version trigger has no documents");
        };
        // LastClose may already have retired the entry, but its Written runs
        // were captured by the open document's writer.
        let mode = if matches!(event, Written { .. }) {
            Publication::Write(at)
        } else {
            Publication::Event(at)
        };
        let open = match event {
            Written {
                reason: WriteReason::LastClose,
                ..
            } => true,
            Removed { .. } => docs.text(path).is_some(),
            _ => docs.write_state(path).is_some(),
        };
        let (path, text, spans) = (path.to_owned(), text.clone(), spans.to_vec());
        enqueue(tx, move |v| {
            v.make_captured(&path, kind, text, spans, open, mode)
                .map(drop)
        });
    }

    fn move_path(&self, from: &Path, to: &Path) -> Result<()> {
        if from == to {
            return Ok(());
        }
        let _guard = self.lock_publication();
        let Some(last) = store::last(&self.records, from)? else {
            return Ok(());
        };
        let docs_root = self.docs_root()?;
        let rel =
            check_relpath_syntax(to.to_str().context("invalid move destination")?, &docs_root)?;
        let Some(target) = self.resolve_scope(to, &rel, true)? else {
            return Ok(());
        };
        let (feature, scope) = match &target {
            Scope::Feature(name) => (name.as_str(), format!("features/{name}")),
            Scope::Plan(slug) => ("", format!("plans/{slug}")),
        };
        let from = from.to_str().context("invalid move source")?;
        let to = to.to_str().context("invalid move destination")?;
        check_relpath_syntax(from, &docs_root)?;
        if last.scope != target {
            git::keep_scope_tip(&self.root, &last.scope)?;
        }
        self.records.write(|tx| -> Result<()> {
            if last.scope != target {
                for table in ["live_version_people", "live_version_spans"] {
                    tx.execute(&format!("UPDATE {table} SET feature=?2 WHERE version_id IN
                        (SELECT id FROM live_versions WHERE path=?1)"), [from, feature])?;
                }
            }
            // blob_path still names the path in each immutable commit.
            tx.execute("UPDATE live_versions SET path=?2, feature=?3, scope=?4 WHERE path=?1",
                [from, to, feature, &scope])?;
            tx.execute("UPDATE OR REPLACE version_turns SET path=?2, feature=?3 WHERE path=?1",
                [from, to, feature])?;
            tx.execute("UPDATE OR REPLACE live_last_versions SET path=?2, feature=?3, scope=?4 WHERE path=?1",
                [from, to, feature, &scope])?;
            Ok(())
        })
    }
}
