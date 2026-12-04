//! Contracts for `live::disk`: the planner's own writes are never merged back, Claude's changes
//! are attributed to the running turn that named the file, collision notices reach only the
//! person typing there, removed and renamed files keep their unwritten text read-only, and a
//! change to a document nobody has open still emits `BeforeMerge` and `Merged`.
//!
//! Surface these tests pin (the plan's CONTRACT SURFACE and amendments E5, E6, E11, E15):
//! - `DiskMerger::for_tests(docs, turns)` with `on_batch(&Batch)`; the merger may act on the
//!   batch on its own thread, so every check waits for its effect.
//! - `TurnFiles::default()` with `begin(turn_key: &str, chat: &str, asker: Option<PersonId>)`,
//!   `named(turn_key: &str, path: &Path)` and `end(turn_key: &str)`.
//! - Notices go to one connection as JSON control messages; serialised, a passage notice names
//!   `notice`, its kind (`claude_changed`, `removed`), the range and the turn.
//!
//! Every path is doc-relative (`product/f/a.md` names `<root>/doc/product/f/a.md`), like the
//! paths of a watcher `Batch`.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use tempfile::TempDir;
use yrs::sync::SyncMessage;
use yrs::updates::decoder::Decode;
use yrs::updates::encoder::Encode;
use yrs::{ClientID, Doc, GetString, OffsetKind, Options, ReadTxn, Text, Transact, Update};

use super::{DiskMerger, TurnFiles};
use crate::plan_server::hosted::access::FeatureRole;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::ids::ConnId;
use crate::plan_server::live::author::Author;
use crate::plan_server::live::docs::{
    AuthorSpan, FrameOutcome, LiveDocs, LiveEvent, Peer, Roles, Sent, Taps, WriteReason,
};
use crate::plan_server::live::frame::{self, Kind};
use crate::plan_server::live::write::Writer;
use crate::planning::watch::Batch;

const A: &str = "product/f/a.md";
const B: &str = "product/f/b.md";

fn tree(files: &[(&str, &str)]) -> TempDir {
    let dir = TempDir::new().expect("temp dir");
    for (rel, text) in files {
        write_file(&dir, rel, text);
    }
    dir
}

fn write_file(dir: &TempDir, rel: &str, text: &str) {
    let path = dir.path().join("doc").join(rel);
    fs::create_dir_all(path.parent().expect("parent")).expect("create doc dirs");
    fs::write(&path, text).expect("write document");
}

fn file(dir: &TempDir, rel: &str) -> PathBuf {
    dir.path().join("doc").join(rel)
}

fn pid(id: &str) -> PersonId {
    PersonId(id.to_owned())
}

fn peer(conn: u64, person: &str) -> Peer {
    Peer {
        conn: ConnId(conn),
        person: pid(person),
    }
}

fn editors() -> Roles {
    Arc::new(|_: &PersonId, _: &Path| Some(FeatureRole::Editor))
}

fn live(dir: &TempDir) -> (Arc<LiveDocs>, Arc<Taps>, Arc<TurnFiles>) {
    let (docs, taps) = LiveDocs::tapped_for_tests(dir.path(), editors());
    (docs, taps, Arc::new(TurnFiles::default()))
}

/// One tab's copy of a live document.
struct Tab {
    doc: Doc,
    channel: u16,
}

impl Tab {
    fn open(docs: &LiveDocs, who: &Peer, path: &str) -> Self {
        let opened = docs.open(who, path).expect("the editor opens the document");
        let doc = Doc::with_options(Options {
            client_id: ClientID::new(5000 + who.conn.0),
            offset_kind: OffsetKind::Utf16,
            ..Default::default()
        });
        apply(&doc, &opened.step2);
        Self {
            doc,
            channel: opened.channel,
        }
    }

    /// The frame inserting `chunk` at UTF-16 index `at`.
    fn insert(&self, at: u32, chunk: &str) -> Vec<u8> {
        let before = self.doc.transact().state_vector();
        let text = self.doc.get_or_insert_text("text");
        text.insert(&mut self.doc.transact_mut(), at, chunk);
        let update = self.doc.transact().encode_diff_v1(&before);
        frame::encode(
            Kind::Sync,
            self.channel,
            &SyncMessage::Update(update).encode_v1(),
        )
    }

    fn type_in(&self, docs: &LiveDocs, who: &Peer, at: u32, chunk: &str) {
        let outcome = docs.frame(who, &self.insert(at, chunk));
        assert!(
            matches!(outcome, FrameOutcome::Applied),
            "the edit was not applied: {outcome:?}"
        );
    }

    /// Apply every sync frame queued for `conn` on this tab's channel.
    fn learn(&self, taps: &Taps, conn: ConnId) {
        for sent in taps.sent(conn) {
            let Sent::Binary(bytes) = sent else { continue };
            let Some((Kind::Sync, channel, payload)) = frame::decode(&bytes) else {
                continue;
            };
            if channel != self.channel {
                continue;
            }
            if let Ok(SyncMessage::Update(u) | SyncMessage::SyncStep2(u)) =
                SyncMessage::decode_v1(payload)
            {
                apply(&self.doc, &u);
            }
        }
    }

    fn text(&self) -> String {
        let text = self.doc.get_or_insert_text("text");
        let txn = self.doc.transact();
        text.get_string(&txn)
    }
}

fn apply(doc: &Doc, update: &[u8]) {
    let update = Update::decode_v1(update).expect("decode a yrs v1 update");
    doc.transact_mut()
        .apply_update(update)
        .expect("apply the update");
}

fn json_sent(taps: &Taps, conn: ConnId) -> Vec<String> {
    taps.sent(conn)
        .into_iter()
        .filter_map(|sent| match sent {
            Sent::Json(message) => Some(serde_json::to_string(&message).expect("serialise")),
            Sent::Binary(_) => None,
        })
        .collect()
}

fn notices(taps: &Taps, conn: ConnId) -> Vec<String> {
    json_sent(taps, conn)
        .into_iter()
        .filter(|json| json.contains("notice"))
        .collect()
}

fn batch(changed: &[&str], removed: &[&str], renamed: &[(&str, &str)]) -> Batch {
    let paths = |list: &[&str]| list.iter().map(PathBuf::from).collect();
    Batch {
        changed: paths(changed),
        removed: paths(removed),
        renamed: renamed
            .iter()
            .map(|(from, to)| (PathBuf::from(from), PathBuf::from(to)))
            .collect(),
        ..Batch::default()
    }
}

fn eventually<T>(what: &str, probe: impl Fn() -> Option<T>) -> T {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(value) = probe() {
            return value;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(10));
    }
}

/// The merger may decide on its own thread and may wait up to 1 s for a late transcript row.
fn settle() {
    thread::sleep(Duration::from_millis(1500));
}

fn merged(taps: &Taps, path: &str) -> Option<(Author, Arc<str>, Vec<AuthorSpan>)> {
    taps.events().into_iter().find_map(|event| match event {
        LiveEvent::Merged {
            path: p,
            author,
            text,
            spans,
        } if p == Path::new(path) => Some((author, text, spans)),
        _ => None,
    })
}

fn authors_per_byte(spans: &[AuthorSpan]) -> Vec<Author> {
    spans
        .iter()
        .flat_map(|span| std::iter::repeat_n(span.author.clone(), span.len))
        .collect()
}

fn removed_event(taps: &Taps, path: &str) -> Option<Arc<str>> {
    taps.events().into_iter().find_map(|event| match event {
        LiveEvent::Removed {
            path: p, last_text, ..
        } if p == Path::new(path) => Some(last_text),
        _ => None,
    })
}

#[test]
fn own_write_is_not_merged_back() {
    let dir = tree(&[(A, "x\n")]);
    let (docs, taps, turns) = live(&dir);
    let merger = DiskMerger::for_tests(docs.clone(), turns);
    let p = peer(1, "p");
    Tab::open(&docs, &p, A).type_in(&docs, &p, 0, "abc");
    let outcome = docs.write_now(Path::new(A), WriteReason::CtrlS);
    assert!(outcome.is_ok(), "the write failed: {outcome:?}");
    assert_eq!(fs::read_to_string(file(&dir, A)).unwrap(), "abcx\n");

    merger.on_batch(&batch(&[A], &[], &[]));
    settle();
    assert_eq!(docs.text(Path::new(A)).as_deref(), Some("abcx\n"));
    assert!(
        merged(&taps, A).is_none(),
        "the planner's own write was merged back: {:?}",
        taps.events()
    );

    // The merger is live: a real outside change after the own write is merged, once.
    write_file(&dir, A, "abcx\nmore\n");
    merger.on_batch(&batch(&[A], &[], &[]));
    eventually("the outside change merged", || merged(&taps, A));
    assert_eq!(docs.text(Path::new(A)).as_deref(), Some("abcx\nmore\n"));
}

#[test]
fn claude_change_is_attributed_to_the_turn() {
    let dir = tree(&[(A, "a\n"), (B, "b\n")]);
    let (docs, taps, turns) = live(&dir);
    let merger = DiskMerger::for_tests(docs.clone(), turns.clone());
    let p = peer(1, "p");
    let _tabs = (Tab::open(&docs, &p, A), Tab::open(&docs, &p, B));
    turns.begin("s1/t1", "s1", Some(pid("p")));
    turns.named("s1/t1", Path::new(A));
    write_file(&dir, A, "a changed\n");
    write_file(&dir, B, "b changed\n");

    merger.on_batch(&batch(&[A, B], &[], &[]));
    let (a_author, ..) = eventually("a.md merged", || merged(&taps, A));
    let (b_author, ..) = eventually("b.md merged", || merged(&taps, B));
    assert_eq!(
        a_author,
        Author::Claude {
            chat: "s1".into(),
            turn: "s1/t1".into(),
            asker: Some(pid("p")),
        }
    );
    assert_eq!(
        b_author,
        Author::Repository,
        "b.md was not named by the turn"
    );
}

#[test]
fn collision_notice_reaches_only_the_typist() {
    let original = "Para one.\n\nPara two is here.\n\nPara three.\n";
    let dir = tree(&[(A, original)]);
    let (docs, taps, turns) = live(&dir);
    let merger = DiskMerger::for_tests(docs.clone(), turns.clone());
    let (p, q) = (peer(1, "p"), peer(2, "q"));
    let (p_tab, q_tab) = (Tab::open(&docs, &p, A), Tab::open(&docs, &q, A));
    // Inside paragraph 2, after "Para two"; nothing has been written since the open.
    p_tab.type_in(&docs, &p, 19, " TYPED");
    turns.begin("s1/t1", "s1", Some(pid("q")));
    turns.named("s1/t1", Path::new(A));
    write_file(
        &dir,
        A,
        "Para one.\n\nClaude rewrote paragraph two.\n\nPara three.\n",
    );

    merger.on_batch(&batch(&[A], &[], &[]));
    let notice = eventually("p's notice", || notices(&taps, p.conn).into_iter().next());
    assert!(notice.contains("claude_changed"), "{notice}");
    assert!(
        notice.contains("s1/t1"),
        "the notice does not name the turn: {notice}"
    );
    assert!(
        notice.contains("range"),
        "the notice does not name the range: {notice}"
    );
    settle();
    assert!(
        notices(&taps, q.conn).is_empty(),
        "q was notified: {:?}",
        notices(&taps, q.conn)
    );
    let live = docs.text(Path::new(A)).expect("a.md stays open");
    assert!(live.contains("TYPED"), "p's typing was lost: {live:?}");
    q_tab.learn(&taps, q.conn);
    assert_eq!(q_tab.text(), live, "q's copy diverged from the live text");
}

#[test]
fn removed_file_turns_read_only_and_keeps_text() {
    let dir = tree(&[(A, "hello\n")]);
    let (docs, taps, turns) = live(&dir);
    let clock = Arc::new(Mutex::new(Instant::now()));
    let source = clock.clone();
    let writer: Arc<Writer> =
        Writer::for_tests(docs.clone(), Arc::new(move || *source.lock().unwrap()));
    docs.set_writer(writer.clone());
    let merger = DiskMerger::for_tests(docs.clone(), turns);
    let p = peer(1, "p");
    let tab = Tab::open(&docs, &p, A);
    tab.type_in(&docs, &p, 0, "unsaved ");
    fs::remove_file(file(&dir, A)).expect("delete a.md");

    merger.on_batch(&batch(&[], &[A], &[]));
    let last = eventually("the Removed event", || removed_event(&taps, A));
    assert!(
        last.contains("unsaved"),
        "the unwritten text was lost: {last:?}"
    );
    eventually("p's removed notice", || {
        notices(&taps, p.conn)
            .into_iter()
            .find(|n| n.contains("removed"))
    });
    let refused = docs.frame(&p, &tab.insert(0, "more "));
    assert!(
        matches!(refused, FrameOutcome::Refused(_)),
        "got {refused:?}"
    );

    docs.close(&p, tab.channel);
    *clock.lock().unwrap() += Duration::from_secs(3);
    writer.tick();
    thread::sleep(Duration::from_millis(200));
    assert!(!file(&dir, A).exists(), "the removed file was recreated");
}

#[test]
fn disk_merge_after_own_write_keeps_text_once() {
    let dir = tree(&[(A, "one ")]);
    let (docs, taps, turns) = live(&dir);
    let merger = DiskMerger::for_tests(docs.clone(), turns);
    let p = peer(1, "p");
    Tab::open(&docs, &p, A).type_in(&docs, &p, 4, "two ");
    let outcome = docs.write_now(Path::new(A), WriteReason::CtrlS);
    assert!(outcome.is_ok(), "the write failed: {outcome:?}");
    assert_eq!(fs::read_to_string(file(&dir, A)).unwrap(), "one two ");
    write_file(&dir, A, "zero one two ");

    merger.on_batch(&batch(&[A], &[], &[]));
    let (_, _, spans) = eventually("the Merged event", || merged(&taps, A));
    assert_eq!(docs.text(Path::new(A)).as_deref(), Some("zero one two "));
    let authors = authors_per_byte(&spans);
    assert_eq!(authors.len(), "zero one two ".len(), "spans: {spans:?}");
    assert!(
        authors[..5].iter().all(|a| *a == Author::Repository),
        "'zero ' is not the repository's: {spans:?}"
    );
}

#[test]
fn renamed_file_keeps_old_editor_read_only() {
    let dir = tree(&[(A, "hello\n")]);
    let (docs, taps, turns) = live(&dir);
    let merger = DiskMerger::for_tests(docs.clone(), turns);
    let p = peer(1, "p");
    let tab = Tab::open(&docs, &p, A);
    tab.type_in(&docs, &p, 0, "unsaved ");
    fs::rename(file(&dir, A), file(&dir, B)).expect("rename a.md to b.md");

    merger.on_batch(&batch(&[], &[], &[(A, B)]));
    let moved = |e: &LiveEvent| matches!(e, LiveEvent::Moved { from, to } if from == Path::new(A) && to == Path::new(B));
    let events = eventually("Removed then Moved", || {
        let events = taps.events();
        events.iter().any(moved).then_some(events)
    });
    let removed_at = events.iter().position(|e| {
        matches!(e, LiveEvent::Removed { path, last_text, .. }
            if path == Path::new(A) && last_text.contains("unsaved"))
    });
    let moved_at = events.iter().position(moved);
    assert!(
        removed_at.is_some() && removed_at < moved_at,
        "events: {events:?}"
    );
    let refused = docs.frame(&p, &tab.insert(0, "more "));
    assert!(
        matches!(refused, FrameOutcome::Refused(_)),
        "got {refused:?}"
    );
    assert_eq!(
        docs.text(Path::new(B)),
        None,
        "the live entry moved to b.md"
    );

    docs.close(&p, tab.channel);
    thread::sleep(Duration::from_millis(500));
    assert!(!file(&dir, A).exists(), "the old path was recreated");
    let b = fs::read_to_string(file(&dir, B)).expect("b.md");
    assert!(
        !b.contains("unsaved"),
        "the old path's text was written into b.md: {b:?}"
    );
}

#[test]
fn closed_document_change_emits_merged() {
    let dir = tree(&[(B, "old\n")]);
    let (docs, taps, turns) = live(&dir);
    let merger = DiskMerger::for_tests(docs.clone(), turns.clone());
    turns.begin("s1/t1", "s1", None);
    turns.named("s1/t1", Path::new(B));
    write_file(&dir, B, "new\n");

    merger.on_batch(&batch(&[B], &[], &[]));
    eventually("b.md merged", || merged(&taps, B));
    let events = taps.events();
    let before_at = events.iter().position(|e| {
        matches!(e, LiveEvent::BeforeMerge { path, text, .. }
            if path == Path::new(B) && &**text == "old\n")
    });
    let merged_at = events
        .iter()
        .position(|e| matches!(e, LiveEvent::Merged { path, .. } if path == Path::new(B)));
    assert!(
        before_at.is_some() && before_at < merged_at,
        "events: {events:?}"
    );
    let (author, text, spans) = merged(&taps, B).expect("merged");
    assert!(
        matches!(&author, Author::Claude { turn, .. } if turn == "s1/t1"),
        "author: {author:?}"
    );
    assert_eq!(&*text, "new\n");
    assert_eq!(
        spans,
        [AuthorSpan { len: 4, author }],
        "one span over the whole text"
    );
    assert_eq!(docs.text(Path::new(B)), None, "nobody opened b.md");
}
