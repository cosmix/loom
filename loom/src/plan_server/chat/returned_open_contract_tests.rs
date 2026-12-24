//! Contract: returned text stays with the server until a connection has written its open
//! frames. A tab that closes before that leaves the text for the browser's next tab.

use std::sync::{mpsc, Arc};

use serde_json::{json, Value};

use super::lock;
use super::returned::tag;
use super::tests::{browser, Fixture};
use crate::plan_server::ids::{BrowserId, ConnCtx};

const KEPT: &str = "keep this";

/// A connection whose open frames are built and never reported written.
struct Opening {
    conn: ConnCtx,
    /// The `queue_returned` frames among its open frames.
    returned: Vec<Value>,
    _queue: mpsc::Receiver<Arc<String>>,
}

impl Opening {
    fn start(f: &Fixture, browser: &BrowserId) -> Opening {
        let conn = f.ctx.conn_ctx(browser.clone());
        let queue = f.ctx.hub().register(&conn);
        f.ctx.authoring().connection_opened(browser);
        let frames = f.ctx.hub().open_frames(&conn);
        let parsed = frames
            .iter()
            .map(|frame| serde_json::from_str::<Value>(frame).unwrap());
        Opening {
            conn,
            returned: parsed.filter(|f| f["frame"] == "queue_returned").collect(),
            _queue: queue,
        }
    }

    /// What the socket loop does when a write fails.
    fn close(self, f: &Fixture) {
        f.ctx.hub().unregister(self.conn.id);
        f.ctx.hub().closed(&self.conn);
    }
}

#[test]
fn failed_open_keeps_the_text() {
    let f = Fixture::new(false);
    let holder = browser();
    lock(&f.ctx.services().chat_state().returned).prior = Some(tag(&holder));
    let kept = f.bridge.return_input("session-1", vec![KEPT.to_owned()]);
    assert_eq!(kept, Ok(()), "the returned text was not saved");
    let expected = [json!({"type": "chat", "frame": "queue_returned",
        "texts": [KEPT], "cause": "recovery"})];

    let first = Opening::start(&f, &holder);
    assert_eq!(first.returned, expected, "the first tab was not offered it");
    first.close(&f);

    let second = Opening::start(&f, &holder);
    assert_eq!(
        second.returned, expected,
        "the text was lost with the tab that never finished opening"
    );
}
