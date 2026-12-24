//! Input a restart returns: texts the last server accepted and never saw confirmed
//! (`BridgeEvent::InputReturned`) go back to the browser that held authoring then, as one
//! `queue_returned` frame with the cause `recovery`. Authoring is memory only and a restart
//! frees it, so two runtime files carry the state across: `chat-holder.json` (who held
//! authoring last; a free keeps it) and `returned-input.json` (what waits for that browser).
//! Both name a browser by the hash of its cookie, never the cookie itself.
//!
//! A tab that opens claims the entries its opening frames carry. They stay saved until those
//! frames are sent, which here means written to the socket; a tab that drops before then
//! releases them. A frame handed over later goes to one tab that has finished opening and
//! counts once it is queued for that tab, so a tab that drops with the frame still in its
//! queue loses it. When no tab can queue it, the entries stay saved.
//!
//! Lock order: `ChatState::returned`, then the hub. The hub calls no hook while it holds its
//! lock, nor from inside a send: a send that drops a full tab runs no close hook there.

use std::collections::HashMap;
use std::os::fd::AsRawFd;
use std::path::Path;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::{lock, ChatState};
use crate::fs::safe_fs::{safe_open_dirfd, safe_remove_in_workdir};
use crate::fs::safe_read::{is_not_found, read_bounded};
use crate::fs::safe_replace::replace_private;
use crate::plan_server::authoring::AuthoringEvent;
use crate::plan_server::context::PlanContext;
use crate::plan_server::ids::{BrowserId, ConnCtx, ConnId};
use crate::plan_server::wire::chat::{ChatFrame, QueueReturnCause};
use crate::plan_server::wire::message::PlanMessage;
use crate::plan_session::bridge::input_unsaved;

const HOLDER_FILE: &str = "chat-holder.json";
pub(super) const RETURNED_FILE: &str = "returned-input.json";
const MAX_BYTES: usize = 8 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
struct HolderFile {
    holder: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Entry {
    /// The tag of the browser the texts wait for. `None`: no holder file was readable at the
    /// restart, so only a solo planner can return them to the first tab that opens.
    pub(super) holder: Option<String>,
    pub(super) texts: Vec<String>,
    /// The opening connection whose frames carry these texts.
    #[serde(skip)]
    pub(super) claim: Option<ConnId>,
}

#[derive(Default, Serialize, Deserialize)]
struct EntriesFile<T = Vec<Entry>> {
    entries: T,
}

/// The returned input of this server run.
#[derive(Default)]
pub(super) struct Returned {
    pub(super) unreadable: bool,
    /// The tag of the browser that held authoring when the last server stopped.
    pub(super) prior: Option<String>,
    pub(super) entries: Vec<Entry>,
    /// The connections whose opening frames are written, with their browsers.
    pub(super) opened: HashMap<ConnId, BrowserId>,
}

pub(super) fn tag(browser: &BrowserId) -> String {
    crate::utils::sha256_hex(browser.as_str().as_bytes())
}

fn read_file<T: for<'de> Deserialize<'de>>(ctx: &PlanContext, name: &str) -> Result<Option<T>, ()> {
    let dir = &ctx.runtime().dir;
    match read_bounded(dir, Path::new(name), MAX_BYTES) {
        Ok(bytes) => serde_json::from_slice(&bytes).map(Some).map_err(|_| {
            tracing::warn!(file = name, "cannot parse the returned-input state");
        }),
        Err(error) if is_not_found(&error) => Ok(None),
        Err(error) => {
            tracing::warn!(file = name, %error, "cannot read the returned-input state");
            Err(())
        }
    }
}

/// Whether the file was written.
fn write_file(ctx: &PlanContext, name: &str, bytes: &[u8]) -> bool {
    let dir = &ctx.runtime().dir;
    match replace_private(dir, Path::new(name), bytes) {
        Ok(_) => true,
        Err(error) => {
            tracing::warn!(file = name, %error, "cannot save the returned-input state");
            false
        }
    }
}

fn remove_file(ctx: &PlanContext, name: &str) {
    let dir = &ctx.runtime().dir;
    let removed =
        safe_open_dirfd(dir).and_then(|fd| safe_remove_in_workdir(fd.as_raw_fd(), Path::new(name)));
    if let Err(error) = removed {
        if !is_not_found(&error) {
            tracing::warn!(file = name, %error, "cannot remove the returned-input state");
        }
    }
}

/// What the last server left; read before any hook or recovery exists.
pub(super) fn load(ctx: &PlanContext) -> Returned {
    let prior = read_file::<HolderFile>(ctx, HOLDER_FILE)
        .ok()
        .flatten()
        .map(|file| file.holder);
    let entries = read_file::<EntriesFile>(ctx, RETURNED_FILE);
    Returned {
        prior,
        unreadable: entries.is_err(),
        entries: entries.ok().flatten().unwrap_or_default().entries,
        opened: HashMap::new(),
    }
}

/// Keep `chat-holder.json` naming whoever held authoring last (overwritten on each take).
pub(super) fn follow_holder(ctx: &Arc<PlanContext>) {
    let weak = Arc::downgrade(ctx);
    ctx.authoring().subscribe(Box::new(move |event| {
        let Some(ctx) = weak.upgrade() else {
            return;
        };
        match event {
            AuthoringEvent::Taken { .. } => {
                let Some(browser) = ctx.authoring().holder_browser() else {
                    return;
                };
                let file = HolderFile {
                    holder: tag(&browser),
                };
                match serde_json::to_vec(&file) {
                    Ok(bytes) => {
                        write_file(&ctx, HOLDER_FILE, &bytes);
                    }
                    Err(error) => tracing::warn!(%error, "cannot encode the chat holder"),
                }
            }
            // The file keeps naming the last holder after authoring is freed: a Failed chat
            // frees authoring while its queued input is still to be returned, and a restart
            // then must hand that input to the same browser, not to whichever tab opens first.
            AuthoringEvent::Freed { .. } | AuthoringEvent::Away { .. } | AuthoringEvent::Back => {}
        }
    }));
}

/// Write the waiting entries, or remove the file when none wait; whether the file now holds
/// them. Entries are persisted when they arrive, and again once the frame carrying them is
/// sent (written to the socket at open, queued for the tab afterwards): a failed write can
/// deliver twice, never lose.
fn persist(ctx: &PlanContext, entries: &[Entry]) -> bool {
    if entries.is_empty() {
        remove_file(ctx, RETURNED_FILE);
        return true;
    }
    let file = EntriesFile { entries };
    match serde_json::to_vec(&file) {
        Ok(bytes) => write_file(ctx, RETURNED_FILE, &bytes),
        Err(error) => {
            tracing::warn!(%error, "cannot encode the returned input");
            false
        }
    }
}

/// Keep the newest suffix that fits, including the JSON envelope and array separators.
fn hosted_start(entries: &[Entry]) -> serde_json::Result<usize> {
    let mut size = serde_json::to_vec(&EntriesFile::<Vec<Entry>>::default())?.len();
    for (index, entry) in entries.iter().enumerate().rev() {
        size += serde_json::to_vec(entry)?.len() + usize::from(index + 1 < entries.len());
        if size > MAX_BYTES {
            return Ok(index + 1);
        }
    }
    Ok(0)
}

fn persist_hosted(ctx: &PlanContext, entries: &mut Vec<Entry>) {
    match hosted_start(entries) {
        Ok(start) if start == entries.len() => {
            // Recovery keeps a single oversized arrival. Older saved entries still fit.
            tracing::warn!(dropped = 1, "returned input exceeds the hosted queue limit");
        }
        Ok(start) if persist(ctx, &entries[start..]) => {
            if start > 0 {
                entries.drain(..start);
                tracing::warn!(dropped = start, "trimmed the hosted returned-input queue");
            }
            return;
        }
        Ok(_) => {}
        Err(error) => tracing::warn!(%error, "cannot encode the returned input"),
    }
    entries.pop();
    input_unsaved();
}

/// Whether an entry held for `holder` goes to the browser tagged `own`.
fn waits_for(holder: &Option<String>, own: &str) -> bool {
    holder.as_deref().is_none_or(|waiting| waiting == own)
}

/// Remove the unclaimed entries of the browser tagged `own`.
fn drain(entries: &mut Vec<Entry>, own: &str) {
    entries.retain(|entry| entry.claim.is_some() || !waits_for(&entry.holder, own));
}

/// Send what waits unclaimed for `browser` to one of its tabs that has finished opening. A tab
/// still writing its opening frames would lose a queued text if that write failed. The entries
/// are removed only once a tab has queued them; when none does, they stay saved.
fn hand_over(ctx: &PlanContext, returned: &mut Returned, browser: &BrowserId) {
    let own = tag(browser);
    let waiting = returned.entries.iter();
    let texts: Vec<String> = waiting
        .filter(|entry| entry.claim.is_none() && waits_for(&entry.holder, &own))
        .flat_map(|entry| entry.texts.iter().cloned())
        .collect();
    if texts.is_empty() {
        return;
    }
    let message = frame(texts);
    let mut finished = returned.opened.iter().filter(|(_, open)| *open == browser);
    if !finished.any(|(id, _)| ctx.hub().queue_for_conn(*id, &message)) {
        return;
    }
    // The frame goes first: a crash between the send and this write delivers twice, never loses.
    drain(&mut returned.entries, &own);
    let _ = persist(ctx, &returned.entries);
}

fn frame(texts: Vec<String>) -> PlanMessage {
    PlanMessage::Chat(Box::new(ChatFrame::QueueReturned {
        texts,
        cause: Some(QueueReturnCause::Recovery),
    }))
}

pub(super) fn input_returned(ctx: &PlanContext, state: &ChatState, texts: &[String]) {
    if !ctx.is_hosted() {
        on_returned(ctx, state, texts.to_vec());
    }
}

/// Recovery returned `texts`: keep them for the prior holder and hand them now
/// to one of its tabs that has finished opening, when there is one. Recovery
/// removes the session's own copy once this returns, so a failed first write
/// reports it (`input_unsaved`) and recovery keeps that copy.
pub(super) fn on_returned(ctx: &PlanContext, state: &ChatState, texts: Vec<String>) {
    let mut returned = lock(&state.returned);
    if returned.unreadable {
        tracing::warn!(
            count = texts.len(),
            "preserving unreadable returned-input state"
        );
        input_unsaved();
        return;
    }
    let holder = returned.prior.clone();
    returned.entries.push(Entry {
        holder: holder.clone(),
        texts,
        claim: None,
    });
    if ctx.is_hosted() {
        persist_hosted(ctx, &mut returned.entries);
        return;
    }
    if !persist(ctx, &returned.entries) {
        input_unsaved();
    }
    let mut open = returned.opened.values();
    let holding = open.find(|browser| Some(tag(browser)) == holder).cloned();
    if let Some(browser) = holding {
        hand_over(ctx, &mut returned, &browser);
    }
}

/// A tab opens: the frame carrying what waits for its browser, after the snapshot. The entries
/// stay saved, claimed by this connection, until [`opened`] or [`release`].
pub(super) fn on_open(ctx: &PlanContext, state: &ChatState, conn: &ConnCtx) -> Option<PlanMessage> {
    // Existing recovery records identify only a browser. Its next signed-in person
    // may be different, even when the browser still presents the same cookie.
    if ctx.is_hosted() {
        return None;
    }
    let mut returned = lock(&state.returned);
    let own = tag(&conn.browser);
    let mut texts = Vec::new();
    for entry in &mut returned.entries {
        if entry.claim.is_none() && waits_for(&entry.holder, &own) {
            entry.claim = Some(conn.id);
            texts.extend_from_slice(&entry.texts);
        }
    }
    (!texts.is_empty()).then(|| frame(texts))
}

/// The opening frames of `conn` are written to its socket: forget what they carried, then hand
/// it whatever arrived for its browser meanwhile.
pub(super) fn opened(ctx: &PlanContext, state: &ChatState, conn: &ConnCtx) {
    if ctx.is_hosted() {
        return;
    }
    let mut returned = lock(&state.returned);
    returned.opened.insert(conn.id, conn.browser.clone());
    let before = returned.entries.len();
    returned
        .entries
        .retain(|entry| entry.claim != Some(conn.id));
    if returned.entries.len() != before {
        let _ = persist(ctx, &returned.entries);
    }
    hand_over(ctx, &mut returned, &conn.browser);
}

/// `conn` closed: free what it claimed and never sent, for another finished tab of its browser
/// or else the next tab to open.
pub(super) fn release(ctx: &PlanContext, state: &ChatState, conn: &ConnCtx) {
    let mut returned = lock(&state.returned);
    returned.opened.remove(&conn.id);
    let mut freed = false;
    for entry in &mut returned.entries {
        if entry.claim == Some(conn.id) {
            entry.claim = None;
            freed = true;
        }
    }
    if freed {
        hand_over(ctx, &mut returned, &conn.browser);
    }
}
