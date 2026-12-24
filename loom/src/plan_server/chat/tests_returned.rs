//! Returned input: what waits for the browser that held authoring before a restart.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};

use super::guidance::FixedGuidance;
use super::install_with;
use super::returned::{load, on_returned, tag, Returned, RETURNED_FILE};
use super::tests::{browser, wait_until, FakeHost, Fixture};
use super::{lock, ChatState};
use crate::plan_server::authoring::{FreeReason, Take};
use crate::plan_server::context::{BindInfo, PlanContext};
use crate::plan_server::ids::{BrowserId, ConnCtx};
use crate::plan_server::prereq::ReadOnly;
use crate::plan_server::wire::message::PlanMessage;
use crate::plan_server::ws::hub::QUEUE_DEPTH;
use crate::plan_session::bridge::take_unsaved;
use crate::planning::runtime::{create_runtime_dir, runtime_paths_under};
use crate::planning::watch::OwnWrites;

const KEPT: &str = "keep this";

fn expected() -> Value {
    json!({"type": "chat", "frame": "queue_returned", "texts": [KEPT], "cause": "recovery"})
}

fn state_of(f: &Fixture) -> Arc<ChatState> {
    Arc::clone(f.ctx.services().chat_state())
}

/// `f` as a restarted server sees it: `holder` held authoring before the restart.
fn restarted(f: &Fixture, holder: &BrowserId) -> Arc<ChatState> {
    let state = state_of(f);
    *lock(&state.returned) = Returned {
        prior: Some(tag(holder)),
        ..Returned::default()
    };
    state
}

fn waiting(f: &Fixture) -> bool {
    f.ctx.runtime().dir.join(RETURNED_FILE).exists()
}

#[test]
fn only_the_prior_holders_new_tab_gets_the_returned_input() {
    let f = Fixture::new(false);
    let (holder, other) = (browser(), browser());
    let state = restarted(&f, &holder);
    on_returned(&f.ctx, &state, vec![KEPT.to_owned()]);
    assert!(waiting(&f), "the input was not saved");

    let bystander = f.connect(&other);
    assert!(
        !bystander
            .opened
            .iter()
            .any(|f| f["frame"] == "queue_returned"),
        "another browser got it: {:?}",
        bystander.opened
    );
    assert!(waiting(&f), "another browser's tab took it");

    let returning = f.connect(&holder);
    assert!(
        returning.opened.contains(&expected()),
        "{:?}",
        returning.opened
    );
    assert!(!waiting(&f), "the delivered input stayed on disk");
    let again = f.connect(&holder);
    assert!(!again.opened.iter().any(|f| f["frame"] == "queue_returned"));
}

#[test]
fn an_open_holder_tab_gets_the_returned_input_at_once() {
    let f = Fixture::new(false);
    let holder = browser();
    let state = restarted(&f, &holder);
    let tab = f.connect(&holder);
    assert!(!tab.opened.iter().any(|f| f["frame"] == "queue_returned"));

    on_returned(&f.ctx, &state, vec![KEPT.to_owned()]);

    wait_until("the returned frame", || tab.frames().contains(&expected()));
    assert!(!waiting(&f), "the delivered input stayed on disk");
}

/// A chat that ended Failed frees authoring while its queued input is still to come back; a
/// restart before teardown must still name that browser, so another browser's first tab gets
/// nothing.
#[test]
fn a_freed_holders_returned_input_goes_only_to_that_holders_browser() {
    let f = Fixture::new(false);
    let (holder, other) = (browser(), browser());
    let tab = f.connect(&holder);
    f.ctx
        .authoring()
        .require(&holder, &tab.conn.public_id, Take::TakeIfFree, false)
        .unwrap();
    f.ctx
        .authoring()
        .release(FreeReason::Released("the chat ended"));
    assert!(f.ctx.authoring().holder().is_none());

    let state = state_of(&f);
    *lock(&state.returned) = load(&f.ctx);
    on_returned(&f.ctx, &state, vec![KEPT.to_owned()]);

    let bystander = f.connect(&other);
    assert!(
        !bystander
            .opened
            .iter()
            .any(|f| f["frame"] == "queue_returned"),
        "another browser got the freed holder's input: {:?}",
        bystander.opened
    );
    assert!(waiting(&f), "another browser's tab took it");
    let returning = f.connect(&holder);
    assert!(
        returning.opened.contains(&expected()),
        "{:?}",
        returning.opened
    );
}

/// Recovery removes its own copy of the input once `on_returned` returns: a first write that
/// failed must tell it to keep that copy.
#[test]
fn an_input_that_cannot_be_saved_is_reported_to_recovery() {
    let f = Fixture::new(false);
    let state = restarted(&f, &browser());
    // A directory in the file's place makes the replace fail.
    std::fs::create_dir(f.ctx.runtime().dir.join(RETURNED_FILE)).unwrap();
    assert!(!take_unsaved());

    on_returned(&f.ctx, &state, vec![KEPT.to_owned()]);
    assert!(take_unsaved(), "the failed write went unreported");

    std::fs::remove_dir(f.ctx.runtime().dir.join(RETURNED_FILE)).unwrap();
    on_returned(&f.ctx, &state, vec![KEPT.to_owned()]);
    assert!(!take_unsaved(), "a saved input was reported unsaved");
}

/// A context that shutdown dropped can no longer save the input: the listener must say so,
/// or recovery removes the session's own copy and the text is lost.
#[test]
fn input_returned_after_the_context_dropped_is_reported_unsaved() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("project");
    std::fs::create_dir_all(root.join("doc/product")).unwrap();
    let local = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 7272);
    let bind = BindInfo::new(local, &"ab".repeat(32));
    let runtime = runtime_paths_under(&tmp.path().join("loom-home"), &root).unwrap();
    create_runtime_dir(&runtime).unwrap();
    let ctx = PlanContext::new(
        root.clone(),
        ReadOnly::from_problems(vec![]),
        bind,
        OwnWrites::default(),
    );
    let ctx = Arc::new(ctx.unwrap().with_runtime(runtime.clone()));
    install_with(
        &ctx,
        Arc::new(FakeHost::default()),
        Arc::new(FixedGuidance),
        move |config| {
            config.runtime = runtime;
            config.home = root.join("home");
            config.tick = Duration::from_millis(20);
        },
    );
    let bridge = ctx.services().bridge().unwrap();
    let (tx, rx) = mpsc::channel();
    bridge.on_recovered(Box::new(move |_| tx.send(()).unwrap_or_default()));
    rx.recv_timeout(Duration::from_secs(5)).expect("recovery");

    let kept = bridge.return_input("session-1", vec![KEPT.to_owned()]);
    assert_eq!(kept, Ok(()), "a live context saves the input");
    // Background threads upgrade their weak handle for a moment on each tick; the context is
    // gone only once the last of those holds ends.
    let weak = Arc::downgrade(&ctx);
    drop(ctx);
    wait_until("the context to drop", || weak.strong_count() == 0);
    let lost = bridge.return_input("session-1", vec![KEPT.to_owned()]);
    assert!(
        lost.is_err(),
        "the dropped context's input counted as saved"
    );
}

/// A tab whose opening frames are built and not yet written.
struct Opening {
    conn: ConnCtx,
    carried: Vec<Value>,
    queue: mpsc::Receiver<Arc<String>>,
}

impl Opening {
    fn start(f: &Fixture, browser: &BrowserId) -> Opening {
        let conn = f.ctx.conn_ctx(browser.clone());
        let queue = f.ctx.hub().register(&conn);
        f.ctx.authoring().connection_opened(browser);
        let frames = f.ctx.hub().open_frames(&conn);
        let carried = frames.iter().map(|frame| parse(frame)).collect();
        Opening {
            conn,
            carried,
            queue,
        }
    }

    fn finish(&self, f: &Fixture) {
        f.ctx.hub().opened(&self.conn);
    }

    fn close(&self, f: &Fixture) {
        f.ctx.hub().unregister(self.conn.id);
        f.ctx.hub().closed(&self.conn);
    }

    /// The returned-input frames queued for the tab since the last call.
    fn queued(&self) -> Vec<Value> {
        let frames = self.queue.try_iter().map(|frame| parse(&frame));
        frames.filter(is_returned).collect()
    }

    fn carried(&self) -> Vec<Value> {
        self.carried
            .iter()
            .filter(|f| is_returned(f))
            .cloned()
            .collect()
    }
}

fn parse(frame: &str) -> Value {
    serde_json::from_str(frame).unwrap()
}

fn is_returned(frame: &Value) -> bool {
    frame["frame"] == "queue_returned"
}

/// A restarted server with one returned text waiting for the returned browser.
fn holding() -> (Fixture, Arc<ChatState>, BrowserId) {
    let f = Fixture::new(false);
    let holder = browser();
    let state = restarted(&f, &holder);
    on_returned(&f.ctx, &state, vec![KEPT.to_owned()]);
    (f, state, holder)
}

#[test]
fn returned_input_stays_saved_until_the_opening_frames_are_written() {
    let (f, _state, holder) = holding();
    let tab = Opening::start(&f, &holder);
    assert_eq!(tab.carried(), [expected()]);
    assert_eq!(load(&f.ctx).entries.len(), 1, "removed before it was sent");

    tab.finish(&f);
    assert!(load(&f.ctx).entries.is_empty());
    assert!(!waiting(&f));
    assert!(tab.queued().is_empty(), "delivered twice");
}

#[test]
fn a_tab_that_closes_while_opening_leaves_the_input_for_the_next() {
    let (f, _state, holder) = holding();
    Opening::start(&f, &holder).close(&f);
    assert!(waiting(&f));

    let next = Opening::start(&f, &holder);
    assert_eq!(next.carried(), [expected()]);
}

#[test]
fn two_tabs_opening_at_once_get_the_input_once() {
    let (f, _state, holder) = holding();
    let first = Opening::start(&f, &holder);
    let second = Opening::start(&f, &holder);
    assert_eq!(first.carried(), [expected()]);
    assert!(second.carried().is_empty());

    second.finish(&f);
    first.finish(&f);
    assert!(first.queued().is_empty());
    assert!(second.queued().is_empty());
    assert!(!waiting(&f));
}

#[test]
fn input_returned_while_a_tab_is_opening_arrives_once_it_has_opened() {
    let f = Fixture::new(false);
    let holder = browser();
    let state = restarted(&f, &holder);
    let tab = Opening::start(&f, &holder);
    on_returned(&f.ctx, &state, vec![KEPT.to_owned()]);
    assert!(tab.queued().is_empty(), "queued behind unwritten frames");
    assert!(waiting(&f));

    tab.finish(&f);
    assert_eq!(tab.queued(), [expected()]);
    assert!(!waiting(&f));
}

#[test]
fn an_open_tab_gets_the_input_when_the_claiming_tab_drops() {
    let (f, _state, holder) = holding();
    let claiming = Opening::start(&f, &holder);
    let second = Opening::start(&f, &holder);
    second.finish(&f);
    assert!(second.queued().is_empty());

    claiming.close(&f);
    assert_eq!(second.queued(), [expected()]);
    assert!(!waiting(&f));
}

/// Fill the tab's text queue so that nothing more can be queued for it.
fn fill_queue(f: &Fixture, tab: &Opening) {
    for _ in 0..QUEUE_DEPTH {
        f.ctx
            .hub()
            .send_to_conn(tab.conn.id, &PlanMessage::SignedOut);
    }
}

#[test]
fn one_of_two_finished_tabs_gets_the_input() {
    let f = Fixture::new(false);
    let holder = browser();
    let state = restarted(&f, &holder);
    let (first, second) = (Opening::start(&f, &holder), Opening::start(&f, &holder));
    first.finish(&f);
    second.finish(&f);

    on_returned(&f.ctx, &state, vec![KEPT.to_owned()]);

    let got = [first.queued(), second.queued()].concat();
    assert_eq!(got, [expected()]);
    assert!(!waiting(&f));
}

#[test]
fn a_finished_tab_gets_the_input_and_an_opening_one_beside_it_does_not() {
    let f = Fixture::new(false);
    let holder = browser();
    let state = restarted(&f, &holder);
    let opening = Opening::start(&f, &holder);
    let open = Opening::start(&f, &holder);
    open.finish(&f);

    on_returned(&f.ctx, &state, vec![KEPT.to_owned()]);

    assert!(opening.queued().is_empty());
    assert_eq!(open.queued(), [expected()]);
    opening.finish(&f);
    assert!(opening.queued().is_empty());
}

#[test]
fn a_tab_with_a_full_queue_leaves_the_input_saved() {
    let f = Fixture::new(false);
    let holder = browser();
    let state = restarted(&f, &holder);
    let full = Opening::start(&f, &holder);
    full.finish(&f);
    fill_queue(&f, &full);

    on_returned(&f.ctx, &state, vec![KEPT.to_owned()]);

    assert!(full.queued().is_empty());
    assert_eq!(load(&f.ctx).entries.len(), 1, "the text was lost");
    assert!(!f.ctx.hub().connections().contains(&full.conn.id));
    full.close(&f);
    assert_eq!(Opening::start(&f, &holder).carried(), [expected()]);
}

#[test]
fn a_full_tab_passes_the_input_to_another_finished_tab() {
    // The hub's tabs are tried in no fixed order, so repeat until a wrong pick is near certain.
    for _ in 0..8 {
        let f = Fixture::new(false);
        let holder = browser();
        let state = restarted(&f, &holder);
        let full = Opening::start(&f, &holder);
        let free = Opening::start(&f, &holder);
        full.finish(&f);
        free.finish(&f);
        fill_queue(&f, &full);

        on_returned(&f.ctx, &state, vec![KEPT.to_owned()]);

        assert_eq!(free.queued(), [expected()]);
        assert!(!waiting(&f));
    }
}
