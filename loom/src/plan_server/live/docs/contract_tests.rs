//! Contracts for `live::docs`: role, lock, path and channel checks on live documents, per-byte
//! authorship, per-recipient fan-out, awareness identity, ordered edit batches and the
//! revision-checked writes (`replace_as`, `save_as`).
//!
//! Every path handed to `LiveDocs` is doc-relative (`product/f/a.md` names
//! `<root>/doc/product/f/a.md`). `Opened.step2` holds the server document's full state as a yrs
//! v1 update. A test client is a UTF-16 yrs document seeded from that update; its edits travel as
//! kind 0 frames carrying `SyncMessage::Update`.

use std::collections::HashMap;
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use tempfile::TempDir;
use yrs::sync::awareness::AwarenessUpdateEntry;
use yrs::sync::{AwarenessUpdate, SyncMessage};
use yrs::updates::decoder::Decode;
use yrs::updates::encoder::Encode;
use yrs::{ClientID, Doc, GetString, OffsetKind, Options, ReadTxn, Text, Transact, Update};

use super::{
    AuthorSpan, EditBatch, FrameOutcome, HunkText, LiveDocs, LiveEvent, Peer, SaveAs, Sent, Taps,
};
use crate::plan_server::files::doc::MAX_EDIT_BYTES;
use crate::plan_server::hosted::access::FeatureRole;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::ids::ConnId;
use crate::plan_server::live::author::Author;
use crate::plan_server::live::frame::{self, Kind};
use crate::plan_server::live::text::position::{map_range_batch, MappedRange};
use crate::planning::sections::normalized_hash;

type Roles = Arc<dyn Fn(&PersonId, &Path) -> Option<FeatureRole> + Send + Sync>;

const A: &str = "product/f/a.md";
const B: &str = "product/f/b.md";

/// A tab's copy of one live document.
struct Client {
    doc: Doc,
}

impl Client {
    fn seeded(client_id: u64, step2: &[u8]) -> Self {
        let doc = Doc::with_options(Options {
            client_id: ClientID::new(client_id),
            offset_kind: OffsetKind::Utf16,
            ..Default::default()
        });
        apply(&doc, step2);
        Self { doc }
    }

    /// Insert `chunk` at a UTF-16 index and return the update the tab would send.
    fn insert(&self, index: u32, chunk: &str) -> Vec<u8> {
        let before = self.doc.transact().state_vector();
        let text = self.doc.get_or_insert_text("text");
        {
            let mut txn = self.doc.transact_mut();
            text.insert(&mut txn, index, chunk);
        }
        self.doc.transact().encode_diff_v1(&before)
    }

    fn learn(&self, update: &[u8]) {
        apply(&self.doc, update);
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

fn tree(files: &[(&str, &str)]) -> TempDir {
    let dir = TempDir::new().expect("temp dir");
    for (rel, text) in files {
        let path = dir.path().join("doc").join(rel);
        fs::create_dir_all(path.parent().expect("parent")).expect("create doc dirs");
        fs::write(&path, text).expect("write document");
    }
    dir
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

/// Every listed person holds the given role in every feature; anyone else is a viewer.
fn roles(table: &[(&str, FeatureRole)]) -> Roles {
    let table: Vec<(PersonId, FeatureRole)> =
        table.iter().map(|(id, role)| (pid(id), *role)).collect();
    Arc::new(move |person: &PersonId, _: &Path| {
        Some(
            table
                .iter()
                .find(|(id, _)| id == person)
                .map_or(FeatureRole::Viewer, |(_, role)| *role),
        )
    })
}

fn editors(ids: &[&str]) -> Roles {
    let table: Vec<(&str, FeatureRole)> = ids.iter().map(|id| (*id, FeatureRole::Editor)).collect();
    roles(&table)
}

fn sync_frame(channel: u16, update: Vec<u8>) -> Vec<u8> {
    frame::encode(
        Kind::Sync,
        channel,
        &SyncMessage::Update(update).encode_v1(),
    )
}

fn awareness_frame(channel: u16, client: u64, clock: u32, json: &str) -> Vec<u8> {
    let mut clients = HashMap::new();
    clients.insert(
        ClientID::new(client),
        AwarenessUpdateEntry {
            clock,
            json: Arc::from(json),
        },
    );
    frame::encode(
        Kind::DocAwareness,
        channel,
        &AwarenessUpdate { clients }.encode_v1(),
    )
}

fn describe(outcome: &FrameOutcome) -> String {
    match outcome {
        FrameOutcome::Applied => "Applied".to_owned(),
        FrameOutcome::Refused(refusal) => format!("Refused({refusal:?})"),
        FrameOutcome::Dropped => "Dropped".to_owned(),
    }
}

fn assert_applied(outcome: FrameOutcome) {
    assert!(
        matches!(outcome, FrameOutcome::Applied),
        "expected Applied, got {}",
        describe(&outcome)
    );
}

fn assert_refused(outcome: FrameOutcome) {
    assert!(
        matches!(outcome, FrameOutcome::Refused(_)),
        "expected Refused, got {}",
        describe(&outcome)
    );
}

fn text_of(docs: &LiveDocs, path: &str) -> Option<String> {
    docs.text(Path::new(path))
}

/// One author per byte of the live text; zero-length runs contribute nothing.
fn authors_per_byte(spans: &[AuthorSpan]) -> Vec<Author> {
    spans
        .iter()
        .flat_map(|span| std::iter::repeat_n(span.author.clone(), span.len))
        .collect()
}

fn spans_of(docs: &LiveDocs, path: &str) -> Vec<Author> {
    authors_per_byte(&docs.spans(Path::new(path)).expect("the document is open"))
}

/// Poll `probe` for up to five seconds: hub sends and edit listeners may run after the call
/// that caused them returns.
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

fn sync_update(payload: &[u8]) -> Option<Vec<u8>> {
    match SyncMessage::decode_v1(payload) {
        Ok(SyncMessage::Update(update) | SyncMessage::SyncStep2(update)) => Some(update),
        _ => None,
    }
}

/// The binary frames queued for `conn` after the first `skip` entries, decoded.
fn binary_frames(sent: &[Sent], skip: usize) -> Vec<(Kind, u16, Vec<u8>)> {
    sent.iter()
        .skip(skip)
        .filter_map(|entry| match entry {
            Sent::Binary(bytes) => frame::decode(bytes)
                .map(|(kind, channel, payload)| (kind, channel, payload.to_vec())),
            _ => None,
        })
        .collect()
}

#[test]
fn viewer_updates_are_refused() {
    let dir = tree(&[(A, "hello")]);
    let docs = LiveDocs::for_tests(
        dir.path(),
        roles(&[("v", FeatureRole::Viewer), ("e", FeatureRole::Editor)]),
    );
    let (v, e) = (peer(1, "v"), peer(2, "e"));
    let opened_v = docs.open(&v, A).expect("a viewer opens the document");
    let opened_e = docs.open(&e, A).expect("an editor opens the document");
    assert!(!opened_v.editable, "a viewer's channel is not editable");
    assert!(opened_e.editable, "an editor's channel is editable");

    let update = Client::seeded(1001, &opened_v.step2).insert(0, "X");
    assert_refused(docs.frame(&v, &sync_frame(opened_v.channel, update.clone())));
    assert_eq!(text_of(&docs, A).as_deref(), Some("hello"));

    assert_applied(docs.frame(&e, &sync_frame(opened_e.channel, update)));
    assert_eq!(text_of(&docs, A).as_deref(), Some("Xhello"));
}

#[test]
fn open_refuses_paths_outside_doc() {
    let outside = TempDir::new().expect("outside dir");
    let secret = outside.path().join("secret.md");
    fs::write(&secret, "secret\n").expect("write outside file");
    let dir = tree(&[(A, "inside\n")]);
    fs::write(dir.path().join("Cargo.toml"), "[package]\n").expect("write Cargo.toml");
    fs::write(dir.path().join("outside.md"), "outside\n").expect("write outside.md");
    let link = dir.path().join("doc/product/f/link.md");
    std::os::unix::fs::symlink(&secret, &link).expect("symlink out of doc/");
    let line = format!("{}\n", "a".repeat(99));
    let big = line.repeat(MAX_EDIT_BYTES / line.len() + 2);
    fs::write(dir.path().join("doc/product/f/big.md"), big).expect("write big.md");

    let docs = LiveDocs::for_tests(dir.path(), editors(&["e"]));
    let e = peer(1, "e");
    for path in [
        "../Cargo.toml",
        "product/../../outside.md",
        "product/f/missing.md",
        "product/f/link.md",
        "product/f/big.md",
    ] {
        assert!(docs.open(&e, path).is_err(), "{path} was opened");
    }
    let inside = docs.open(&e, A).expect("a document inside doc/ opens");
    assert_eq!(Client::seeded(1001, &inside.step2).text(), "inside\n");
}

#[test]
fn unknown_channel_frames_are_dropped() {
    let dir = tree(&[(A, "aaa\n"), (B, "bbb\n"), ("product/f/c.md", "ccc\n")]);
    let docs = LiveDocs::for_tests(dir.path(), editors(&["a", "b"]));
    let (a, b) = (peer(1, "a"), peer(2, "b"));
    let a_on_a = docs.open(&a, A).expect("A opens a.md");
    docs.open(&b, "product/f/c.md").expect("B opens c.md");
    let b_on_b = docs.open(&b, B).expect("B opens b.md");
    assert_ne!(
        a_on_a.channel, b_on_b.channel,
        "precondition: B's b.md channel is not one of A's channels"
    );

    let into_b = Client::seeded(1001, &b_on_b.step2).insert(0, "X");
    for channel in [b_on_b.channel, 999] {
        let outcome = docs.frame(&a, &sync_frame(channel, into_b.clone()));
        assert!(
            matches!(outcome, FrameOutcome::Dropped),
            "channel {channel}: expected Dropped, got {}",
            describe(&outcome)
        );
    }
    let short = docs.frame(&a, &[0u8, 1]);
    assert!(
        matches!(short, FrameOutcome::Dropped),
        "a 2-byte frame: expected Dropped, got {}",
        describe(&short)
    );
    assert_eq!(text_of(&docs, A).as_deref(), Some("aaa\n"));
    assert_eq!(text_of(&docs, B).as_deref(), Some("bbb\n"));
}

#[test]
fn reopen_after_last_close_reads_the_file() {
    let dir = tree(&[(A, "one")]);
    let docs = LiveDocs::for_tests(dir.path(), editors(&["p"]));
    let p = peer(1, "p");
    let first = docs.open(&p, A).expect("first open");
    assert_eq!(text_of(&docs, A).as_deref(), Some("one"));
    docs.close(&p, first.channel);

    fs::write(dir.path().join("doc").join(A), "two").expect("rewrite the file");
    let second = docs.open(&p, A).expect("second open");
    assert_eq!(text_of(&docs, A).as_deref(), Some("two"));
    assert_eq!(Client::seeded(1001, &second.step2).text(), "two");
    assert_ne!(
        first.incarnation, second.incarnation,
        "a rebuilt document gets a new incarnation"
    );
}

#[test]
fn authorship_spans_name_the_last_writer() {
    let dir = tree(&[(A, "base\n")]);
    let docs = LiveDocs::for_tests(dir.path(), editors(&["p", "q"]));
    let (p, q) = (peer(1, "p"), peer(2, "q"));
    let opened_p = docs.open(&p, A).expect("p opens");
    let opened_q = docs.open(&q, A).expect("q opens");
    let (tab_p, tab_q) = (
        Client::seeded(1001, &opened_p.step2),
        Client::seeded(1002, &opened_q.step2),
    );

    let from_p = tab_p.insert(0, "PPPP");
    assert_applied(docs.frame(&p, &sync_frame(opened_p.channel, from_p.clone())));
    tab_q.learn(&from_p);
    let from_q = tab_q.insert(2, "QQ");
    assert_applied(docs.frame(&q, &sync_frame(opened_q.channel, from_q)));
    assert_eq!(text_of(&docs, A).as_deref(), Some("PPQQPPbase\n"));

    let (by_p, by_q) = (Author::Person(pid("p")), Author::Person(pid("q")));
    let mut expected = vec![by_p.clone(), by_p.clone(), by_q.clone(), by_q.clone()];
    expected.extend([by_p.clone(), by_p.clone()]);
    expected.extend(std::iter::repeat_n(Author::Repository, 5));
    assert_eq!(spans_of(&docs, A), expected);

    let claude = Author::Claude {
        chat: "s1".to_owned(),
        turn: "s1/t1".to_owned(),
        asker: None,
    };
    docs.apply_as(Path::new(A), claude.clone(), "PPQQPPBASE\n")
        .expect("apply_as");
    assert_eq!(text_of(&docs, A).as_deref(), Some("PPQQPPBASE\n"));
    let _ = expected.splice(6..10, std::iter::repeat_n(claude, 4));
    assert_eq!(spans_of(&docs, A), expected);
}

#[test]
fn locked_plan_refuses_updates() {
    let plan = "plans/IN_PROGRESS-PLAN-x.md";
    let dir = tree(&[(plan, "plan")]);
    let docs = LiveDocs::for_tests(dir.path(), editors(&["e"]));
    let e = peer(1, "e");
    let opened = docs.open(&e, plan).expect("a running plan opens read-only");
    assert!(!opened.editable, "a running plan is not editable");

    let update = Client::seeded(1001, &opened.step2).insert(0, "X");
    assert_refused(docs.frame(&e, &sync_frame(opened.channel, update)));
    assert_eq!(text_of(&docs, plan).as_deref(), Some("plan"));
}

/// An awareness state as y-codemirror.next writes it: a user and a cursor whose anchor and head
/// are yjs relative-position JSON (the end of the root text "text").
fn cursor_state(user: &str) -> String {
    let at_end = r#"{"tname":"text","assoc":0}"#;
    format!(
        r#"{{"user":{{"id":"{user}","name":"{user}"}},"cursor":{{"anchor":{at_end},"head":{at_end}}}}}"#
    )
}

#[test]
fn awareness_for_another_client_is_dropped() {
    let dir = tree(&[(A, "shared\n")]);
    let docs = LiveDocs::for_tests(dir.path(), editors(&["a", "b"]));
    let (a, b) = (peer(1, "a"), peer(2, "b"));
    let on_a = docs.open(&a, A).expect("a opens").channel;
    let on_b = docs.open(&b, A).expect("b opens").channel;

    let _ = docs.frame(&a, &awareness_frame(on_a, 11, 1, &cursor_state("a")));
    let _ = docs.frame(&b, &awareness_frame(on_b, 22, 1, &cursor_state("b")));
    let mut listed = docs.awareness(Path::new(A));
    listed.sort();
    assert_eq!(listed, vec![(11, pid("a")), (22, pid("b"))]);

    // a tries to remove b's cursor, then to speak for b under its own client id.
    let _ = docs.frame(&a, &awareness_frame(on_a, 22, 2, "null"));
    let _ = docs.frame(&a, &awareness_frame(on_a, 11, 2, &cursor_state("b")));
    let mut listed = docs.awareness(Path::new(A));
    listed.sort();
    assert_eq!(listed, vec![(11, pid("a")), (22, pid("b"))]);
}

#[test]
fn frames_are_encoded_per_recipient_channel() {
    let b_text = "bee\n";
    let dir = tree(&[(A, "ay\n"), (B, b_text)]);
    let (docs, taps) = LiveDocs::tapped_for_tests(dir.path(), editors(&["a", "b", "c"]));
    let (a, b, c) = (peer(1, "a"), peer(2, "b"), peer(3, "c"));
    docs.open(&a, A).expect("A opens a.md");
    let a_on_b = docs.open(&a, B).expect("A opens b.md");
    let b_on_b = docs.open(&b, B).expect("B opens b.md");
    let b_on_a = docs.open(&b, A).expect("B opens a.md");
    assert_ne!(
        a_on_b.channel, b_on_b.channel,
        "precondition: channels differ"
    );

    let before = taps.sent(b.conn).len();
    let update = Client::seeded(1001, &a_on_b.step2).insert(0, "X");
    assert_applied(docs.frame(&a, &sync_frame(a_on_b.channel, update)));

    let expected = format!("X{b_text}");
    let tab_b = Client::seeded(1002, &b_on_b.step2);
    eventually("B's b.md channel to carry A's insert", || {
        let frames = binary_frames(&taps.sent(b.conn), before);
        for (kind, channel, payload) in &frames {
            if matches!(kind, Kind::Sync) && *channel == b_on_b.channel {
                if let Some(update) = sync_update(payload) {
                    tab_b.learn(&update);
                }
            }
        }
        (tab_b.text() == expected).then_some(())
    });
    let stray = binary_frames(&taps.sent(b.conn), before)
        .into_iter()
        .filter(|(_, channel, _)| *channel == b_on_a.channel)
        .count();
    assert_eq!(stray, 0, "a b.md update reached B on its a.md channel");

    let c_on_b = docs.open(&c, B).expect("C opens b.md");
    assert_eq!(Client::seeded(1003, &c_on_b.step2).text(), expected);
}

fn record_batches(docs: &LiveDocs) -> Arc<Mutex<Vec<EditBatch>>> {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&seen);
    let _sub = docs.subscribe_edits(Box::new(move |batch: &EditBatch| {
        sink.lock().expect("batch log").push(batch.clone());
    }));
    seen
}

fn hunk_texts(batch: &EditBatch) -> Vec<(String, String)> {
    batch
        .hunks
        .iter()
        .map(|hunk| (hunk.removed.clone(), hunk.inserted.clone()))
        .collect()
}

fn pair(removed: &str, inserted: &str) -> Vec<(String, String)> {
    vec![(removed.to_owned(), inserted.to_owned())]
}

#[test]
fn edit_batches_arrive_in_order_with_replaced_text() {
    let dir = tree(&[(A, "alpha beta gamma delta\n")]);
    let docs = LiveDocs::for_tests(dir.path(), editors(&["p"]));
    docs.open(&peer(1, "p"), A).expect("p opens");
    let seen = record_batches(&docs);
    let by = Author::Person(pid("p"));
    docs.apply_as(Path::new(A), by.clone(), "alpha BETA gamma delta\n")
        .expect("first apply_as");
    docs.apply_as(Path::new(A), by, "alpha BETA omega delta\n")
        .expect("second apply_as");

    let batches = eventually("two edit batches", || {
        let seen = seen.lock().expect("batch log");
        (seen.len() >= 2).then(|| seen.clone())
    });
    assert_eq!(batches.len(), 2, "one batch per apply_as");
    assert_eq!(batches[1].seq, batches[0].seq + 1, "seq order per path");
    assert_eq!(hunk_texts(&batches[0]), pair("beta", "BETA"));
    assert_eq!(hunk_texts(&batches[1]), pair("gamma", "omega"));

    let before = "alpha BETA gamma delta\n";
    let delta = range_of(before, "delta");
    assert_eq!(
        map_range_batch(&batches[1], delta.clone()),
        MappedRange::Kept(delta)
    );
    let gamma = range_of(before, "gamma");
    assert_eq!(map_range_batch(&batches[1], gamma), MappedRange::Removed);
    assert_rewrite_keeps_matched_words();
}

/// A batch whose one hunk replaces a whole sentence: words that survive inside the replacement
/// keep their anchor (`Moved` to where they are now), which ranges and lengths alone cannot tell.
fn assert_rewrite_keeps_matched_words() {
    let (old, new) = (
        "retention period is ninety days",
        "retention period is thirty days",
    );
    let rewrite = EditBatch {
        path: PathBuf::from(A),
        seq: 1,
        author: Author::Repository,
        hunks: vec![HunkText {
            old: 0..old.len(),
            new: 0..new.len(),
            removed: old.to_owned(),
            inserted: new.to_owned(),
        }],
        before_len: old.len(),
        after_len: new.len(),
    };
    let kept_words = range_of(old, "retention period");
    assert_eq!(
        map_range_batch(&rewrite, kept_words.clone()),
        MappedRange::Moved(kept_words)
    );
}

fn range_of(text: &str, needle: &str) -> Range<usize> {
    let start = text.find(needle).expect("needle present");
    start..start + needle.len()
}

#[test]
fn replace_as_keeps_a_concurrent_keystroke() {
    let original = "one two three\n";
    let dir = tree(&[(A, original)]);
    let docs = LiveDocs::for_tests(dir.path(), editors(&["p"]));
    let p = peer(1, "p");
    let opened = docs.open(&p, A).expect("p opens");
    let two = range_of(original, "two");

    let keystroke = Client::seeded(1001, &opened.step2).insert(0, "Z");
    assert_applied(docs.frame(&p, &sync_frame(opened.channel, keystroke)));
    let accept = || Author::Suggestion {
        suggester: pid("s"),
        accepted_by: pid("p"),
        thread: "t1".to_owned(),
    };

    let shifted = two.start + 1..two.end + 1;
    let replaced = docs
        .replace_as(Path::new(A), accept(), shifted, "two", "2")
        .expect("replace_as on the shifted range");
    assert!(replaced.is_some(), "the shifted range still holds 'two'");
    assert_eq!(text_of(&docs, A).as_deref(), Some("Zone 2 three\n"));

    let stale = docs
        .replace_as(Path::new(A), accept(), two, "two", "2")
        .expect("replace_as on the stale range");
    assert!(stale.is_none(), "the stale range no longer holds 'two'");
    assert_eq!(text_of(&docs, A).as_deref(), Some("Zone 2 three\n"));
}

#[test]
fn replace_from_follows_a_shift_and_never_edits_the_twin_at_the_stale_range() {
    let base = "x1 ab\nx2 ab\nx3 ab\n";
    let dir = tree(&[(A, base)]);
    let docs = LiveDocs::for_tests(dir.path(), editors(&["p"]));
    let author = || Author::Person(pid("p"));
    let middle = 9..11;
    assert_eq!(&base[middle.clone()], "ab");
    docs.apply_as(Path::new(A), author(), "x2 ab\nx3 ab\n")
        .expect("delete the first line");

    let replaced = docs
        .replace_from(Path::new(A), author(), base, middle.clone(), "ab", "AB")
        .expect("replace_from on the shifted passage");
    assert!(replaced.is_some(), "the passage moved, it was not removed");
    let written = fs::read_to_string(dir.path().join("doc").join(A)).expect("read a.md");
    assert_eq!(written, "x2 AB\nx3 ab\n");

    docs.apply_as(Path::new(A), author(), "x3 ab\n")
        .expect("delete the edited line");
    let gone = docs
        .replace_from(Path::new(A), author(), "x2 AB\nx3 ab\n", 3..5, "AB", "ab")
        .expect("replace_from on a removed passage");
    assert!(gone.is_none(), "a removed passage is never edited");
}

#[test]
fn hosted_save_checks_the_live_text() {
    let dir = tree(&[(A, "base\n"), (B, "old b\n")]);
    let (docs, taps) = LiveDocs::tapped_for_tests(dir.path(), editors(&["p", "q"]));
    let p = peer(1, "p");
    let opened = docs.open(&p, A).expect("p opens a.md");
    let typed = Client::seeded(1001, &opened.step2).insert(0, "P");
    assert_applied(docs.frame(&p, &sync_frame(opened.channel, typed)));
    let by_q = Author::Person(pid("q"));

    let stale = docs.save_as(
        Path::new(A),
        by_q.clone(),
        &normalized_hash("base\n"),
        "saved\n",
    );
    match stale.expect("save_as with the file's hash") {
        SaveAs::Conflict { current_text, .. } => assert_eq!(&*current_text, "Pbase\n"),
        SaveAs::Saved { .. } => panic!("a save against the file's hash passed the live text"),
    }
    assert_eq!(text_of(&docs, A).as_deref(), Some("Pbase\n"));

    let fresh = docs.save_as(
        Path::new(A),
        by_q.clone(),
        &normalized_hash("Pbase\n"),
        "saved\n",
    );
    assert!(matches!(
        fresh.expect("save_as with the live hash"),
        SaveAs::Saved { .. }
    ));
    assert_eq!(text_of(&docs, A).as_deref(), Some("saved\n"));
    assert_eq!(spans_of(&docs, A)[..5], vec![by_q.clone(); 5][..]);

    assert_closed_save_is_own_write(&docs, &taps, dir.path(), by_q);
}

/// A closed document's save writes the file and records the hash as LiveDocs' own write, so the
/// watcher's batch for it never comes back as an outside change.
fn assert_closed_save_is_own_write(docs: &LiveDocs, taps: &Taps, root: &Path, by: Author) {
    let closed = docs.save_as(Path::new(B), by, &normalized_hash("old b\n"), "new b\n");
    let hash = match closed.expect("save_as on a closed document") {
        SaveAs::Saved { hash } => hash,
        SaveAs::Conflict { .. } => panic!("the file's own hash conflicted"),
    };
    let on_disk = fs::read_to_string(root.join("doc").join(B)).expect("read b.md");
    assert_eq!(on_disk, "new b\n");
    assert!(
        docs.is_written_hash(Path::new(B), &hash),
        "the watcher must recognise the save as LiveDocs' own write"
    );
    let merged = taps
        .events()
        .into_iter()
        .any(|event| matches!(event, LiveEvent::Merged { .. }));
    assert!(!merged, "a save came back as an outside change");
}

#[test]
fn oversized_update_is_reverted() {
    let line = format!("{}\n", "a".repeat(63));
    let target = MAX_EDIT_BYTES - 10;
    let mut content = line.repeat(target / line.len());
    content.push_str(&"a".repeat(target - content.len()));
    assert_eq!(content.len(), target);
    let dir = tree(&[(A, &content)]);
    let docs = LiveDocs::for_tests(dir.path(), editors(&["p"]));
    let p = peer(1, "p");
    let opened = docs
        .open(&p, A)
        .expect("p opens a document just under the limit");

    let too_much = Client::seeded(1001, &opened.step2).insert(0, &"x".repeat(20));
    let outcome = docs.frame(&p, &sync_frame(opened.channel, too_much));
    assert!(
        matches!(&outcome, FrameOutcome::Refused(refusal) if format!("{refusal:?}").contains("too_large")),
        "expected Refused(too_large), got {}",
        describe(&outcome)
    );
    let text = text_of(&docs, A).expect("still open");
    assert_eq!(text.len(), target, "the oversized insert was reverted");

    let small = Client::seeded(1002, &opened.step2).insert(0, "yyyyy");
    assert_applied(docs.frame(&p, &sync_frame(opened.channel, small)));
    assert_eq!(text_of(&docs, A).map(|text| text.len()), Some(target + 5));
}
