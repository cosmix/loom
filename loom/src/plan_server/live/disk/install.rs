use super::super::Live;
use super::*;
use crate::fs::docs_root::{docs_root_for, DocsRoot};
use crate::plan_server::{context::PlanContext, files::doc::is_markdown};
use crate::plan_session::model::{ChatDelta, Item};
use crate::planning::watch::Batch;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::thread;
use std::time::Duration;

pub(in crate::plan_server::live) fn install_disk_merger(
    ctx: &Arc<PlanContext>,
    live: &Arc<Live>,
) -> Arc<DiskMerger> {
    let turns = Arc::new(TurnFiles::default());
    let previous = baseline(ctx);
    let merger = DiskMerger::new(live.docs.clone(), turns.clone(), previous);
    subscribe_chat(ctx, turns);
    if ctx.is_hosted() {
        spawn(ctx, merger.clone());
    }
    merger
}

// The text store applies a batch before the live worker receives it. Hold the
// previous texts from installation onward, including intervening planner writes.
fn baseline(ctx: &PlanContext) -> Texts {
    let mut previous = Texts::new();
    let Ok(docs_root) = ctx.docs_root() else {
        return previous;
    };
    if let Some(store) = ctx.services().text_store() {
        for doc in &ctx.project().tree.docs {
            if doc.via_symlink || !is_markdown(&doc.path) {
                continue;
            }
            if let (Ok(path), Some(pin)) = (
                doc.path.strip_prefix(docs_root.path()),
                store.current(&doc.path),
            ) {
                let text = if pin.text.contains('\r') {
                    super::super::docs::disk_io::normalize(&pin.text).into()
                } else {
                    pin.text
                };
                previous.insert(path.into(), text);
            }
        }
    }
    previous
}

pub(crate) fn subscribe_chat(ctx: &PlanContext, turns: Arc<TurnFiles>) {
    let Some(bridge) = ctx.services().bridge() else {
        return;
    };
    let root = ctx.root().to_path_buf();
    let observe = move |session: &str, delta: &ChatDelta| match delta {
        ChatDelta::ItemAdded { turn_id, item } | ChatDelta::ItemReplaced { turn_id, item } => {
            name_tool(&turns, &format!("{session}/{turn_id}"), item, &root);
        }
        ChatDelta::TurnAdded { turn } => {
            let key = format!("{session}/{}", turn.id);
            for item in &turn.items {
                name_tool(&turns, &key, item, &root);
            }
        }
        _ => {}
    };
    if bridge.turn_slots().cap.is_some() {
        bridge.subscribe_chat_sessions(Box::new(observe));
    } else {
        let current = Mutex::new(bridge.chat_session_id());
        bridge.subscribe_chat(Box::new(move |delta| {
            let mut session = current.lock().unwrap_or_else(PoisonError::into_inner);
            match delta {
                ChatDelta::Session { session: view } => *session = Some(view.id.clone()),
                ChatDelta::Cleared => *session = None,
                _ => {
                    let id = session.clone();
                    drop(session);
                    if let Some(id) = id {
                        observe(&id, delta);
                    }
                }
            }
        }));
    }
}

fn name_tool(turns: &TurnFiles, turn: &str, item: &Item, root: &Path) {
    let Item::Tool {
        name,
        summary,
        input,
        ..
    } = item
    else {
        return;
    };
    if !matches!(name.as_str(), "Write" | "Edit" | "MultiEdit") {
        return;
    }
    // Long inputs are truncated by the transcript, as are summaries of paths over 200 chars.
    let parsed = serde_json::from_str::<serde_json::Value>(input).ok();
    let raw = parsed
        .as_ref()
        .and_then(|v| v["file_path"].as_str())
        .or_else(|| (summary.chars().count() < 200).then_some(summary.as_str()));
    if let Some(raw) = raw {
        let path = Path::new(raw);
        let relative = path.strip_prefix(root).unwrap_or(path);
        let docs_root = docs_root_for(root).ok();
        if let Some(doc) =
            docs_root.and_then(|docs_root| relative.strip_prefix(docs_root.path()).ok())
        {
            turns.named(turn, doc);
        }
    }
}

fn spawn(ctx: &PlanContext, merger: Arc<DiskMerger>) {
    let root = ctx.root().to_path_buf();
    let (send, receive) = mpsc::channel::<Batch>();
    let stop = Arc::new(AtomicBool::new(false));
    let stopping = stop.clone();
    let worker = thread::Builder::new()
        .name("loom-plan-live-disk".into())
        .spawn(move || {
            while !stopping.load(Ordering::Acquire) {
                match receive.recv_timeout(Duration::from_millis(100)) {
                    Ok(batch) => match docs_root_for(&root) {
                        Ok(docs_root) => merger.on_batch(&doc_relative(batch, &docs_root)),
                        Err(error) => {
                            tracing::warn!("live disk batch dropped: the docs root cannot be resolved: {error:#}");
                        }
                    },
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
            }
        });
    match worker {
        Ok(handle) => {
            ctx.own_worker("loom-plan-live-disk", handle, Some(stop));
            ctx.on_batch(Box::new(move |_, batch| {
                if catch_unwind(AssertUnwindSafe(|| send.send(batch.clone()))).is_err() {
                    tracing::error!("queuing live disk batch panicked");
                }
            }));
        }
        Err(error) => tracing::error!(%error, "could not start live disk merger"),
    }
}

fn doc_relative(batch: Batch, docs_root: &DocsRoot) -> Batch {
    let path = |p: &Path| p.strip_prefix(docs_root.path()).ok().map(Path::to_owned);
    let paths = |v: Vec<PathBuf>| v.iter().filter_map(|p| path(p)).collect();
    Batch {
        added: paths(batch.added),
        changed: paths(batch.changed),
        removed: paths(batch.removed),
        renamed: batch
            .renamed
            .iter()
            .filter_map(|(a, b)| Some((path(a)?, path(b)?)))
            .collect(),
        initial: batch.initial,
    }
}
