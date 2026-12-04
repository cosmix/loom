//! Contracts for `live::write`: the 2 s write schedule, failed writes that keep their edits,
//! the shutdown step, merge-before-write, line-break preservation and the failed last close.
//!
//! Surface these tests pin (the plan's CONTRACT SURFACE and amendments E1, E14):
//! - `WriteScheduler::new(clock)` with `edited(&Path)`, `due(Instant) -> Vec<(PathBuf,
//!   WriteReason)>` and `written(&Path, &WriteOutcome, taken_at: Instant)`.
//! - `Writer::for_tests(docs, clock) -> Arc<Writer>`, `Writer` implementing `DocWriter`,
//!   installed with `LiveDocs::set_writer`, with `tick()`: one scheduler pass on the calling
//!   thread that writes what is due.
//! - `WriteFault::set(&Path, io::ErrorKind)` / `WriteFault::clear(&Path)`: the next writes of
//!   that doc-relative path fail with that error until cleared.
//! - `shutdown_hook(&Arc<LiveDocs>) -> ShutdownHook`.
//!
//! Every path is doc-relative (`product/f/a.md` names `<root>/doc/product/f/a.md`); each test
//! uses its own feature directory so a path-keyed fault never reaches another test.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use tempfile::TempDir;
use yrs::sync::SyncMessage;
use yrs::updates::decoder::Decode;
use yrs::updates::encoder::Encode;
use yrs::{ClientID, Doc, OffsetKind, Options, ReadTxn, Text, Transact, Update};

use super::{shutdown_hook, WriteFault, WriteScheduler, Writer};
use crate::plan_server::hosted::access::FeatureRole;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::ids::ConnId;
use crate::plan_server::live::disk::{DiskMerger, TurnFiles};
use crate::plan_server::live::docs::{
    LiveDocs, Peer, Roles, Sent, Taps, WriteOutcome, WriteReason,
};
use crate::plan_server::live::frame::{self, Kind};
use crate::planning::watch::Batch;

type ClockFn = Arc<dyn Fn() -> Instant + Send + Sync>;

/// A clock the test moves by hand.
#[derive(Clone)]
struct Clock(Arc<Mutex<Instant>>);

impl Clock {
    fn new() -> Self {
        Self(Arc::new(Mutex::new(Instant::now())))
    }

    fn now(&self) -> Instant {
        *self.0.lock().unwrap()
    }

    fn advance(&self, by: Duration) {
        *self.0.lock().unwrap() += by;
    }

    fn source(&self) -> ClockFn {
        let me = self.clone();
        Arc::new(move || me.now())
    }
}

fn tree(files: &[(&str, &[u8])]) -> TempDir {
    let dir = TempDir::new().expect("temp dir");
    for (rel, bytes) in files {
        let path = dir.path().join("doc").join(rel);
        fs::create_dir_all(path.parent().expect("parent")).expect("create doc dirs");
        fs::write(&path, bytes).expect("write document");
    }
    dir
}

fn disk(dir: &TempDir, rel: &str) -> Vec<u8> {
    fs::read(dir.path().join("doc").join(rel)).expect("read the document file")
}

fn disk_text(dir: &TempDir, rel: &str) -> String {
    String::from_utf8(disk(dir, rel)).expect("UTF-8 document")
}

fn peer(conn: u64, person: &str) -> Peer {
    Peer {
        conn: ConnId(conn),
        person: PersonId(person.to_owned()),
    }
}

fn editors() -> Roles {
    Arc::new(|_: &PersonId, _: &Path| Some(FeatureRole::Editor))
}

/// Live documents over `dir` with a writer on `clock` installed.
fn live(dir: &TempDir, clock: &Clock) -> (Arc<LiveDocs>, Arc<Taps>, Arc<Writer>) {
    let (docs, taps) = LiveDocs::tapped_for_tests(dir.path(), editors());
    let writer: Arc<Writer> = Writer::for_tests(docs.clone(), clock.source());
    docs.set_writer(writer.clone());
    (docs, taps, writer)
}

/// `who` opens `path` and inserts `chunk` at UTF-16 index `at`; returns the channel.
fn type_into(docs: &LiveDocs, who: &Peer, path: &str, at: u32, chunk: &str) -> u16 {
    let opened = docs.open(who, path).expect("the editor opens the document");
    let doc = Doc::with_options(Options {
        client_id: ClientID::new(4000 + who.conn.0),
        offset_kind: OffsetKind::Utf16,
        ..Default::default()
    });
    let step2 = Update::decode_v1(&opened.step2).expect("decode step 2");
    doc.transact_mut()
        .apply_update(step2)
        .expect("apply step 2");
    let before = doc.transact().state_vector();
    let text = doc.get_or_insert_text("text");
    text.insert(&mut doc.transact_mut(), at, chunk);
    let update = doc.transact().encode_diff_v1(&before);
    let bytes = frame::encode(
        Kind::Sync,
        opened.channel,
        &SyncMessage::Update(update).encode_v1(),
    );
    let outcome = docs.frame(who, &bytes);
    assert!(
        matches!(
            outcome,
            crate::plan_server::live::docs::FrameOutcome::Applied
        ),
        "the edit was not applied: {outcome:?}"
    );
    opened.channel
}

/// The JSON control messages queued for `conn`, serialised.
fn json_sent(taps: &Taps, conn: ConnId) -> Vec<String> {
    taps.sent(conn)
        .into_iter()
        .filter_map(|sent| match sent {
            Sent::Json(message) => Some(serde_json::to_string(&message).expect("serialise")),
            Sent::Binary(_) => None,
        })
        .collect()
}

fn changed(path: &str) -> Batch {
    Batch {
        changed: vec![PathBuf::from(path)],
        ..Batch::default()
    }
}

/// One step of the typing simulation: edits at 50 ms + k * 300 ms, ticks every 100 ms, so an
/// edit never falls on the instant of a take.
struct Typing {
    scheduler: WriteScheduler,
    clock: Clock,
    start: Instant,
    last_take: Option<Instant>,
    edits: Vec<Instant>,
    writes: Vec<(Duration, WriteReason, Duration)>,
}

impl Typing {
    /// Type until the first edit after the fourth write, about 9 s in; returns the next step.
    fn type_through_four_writes(&mut self) -> u64 {
        let mut ms = 0;
        while self.writes.len() < 4
            || self
                .edits
                .last()
                .zip(self.last_take)
                .is_none_or(|(e, t)| *e < t)
        {
            assert!(
                ms <= 12_000,
                "fewer than four writes in 12 s of typing: {:?}",
                self.writes
            );
            self.step(ms, true);
            ms += 50;
        }
        ms
    }

    /// Advance to `ms` after the start; edit first when it is an edit instant, then poll.
    fn step(&mut self, ms: u64, typing: bool) {
        let target = self.start + Duration::from_millis(ms);
        self.clock.advance(target - self.clock.now());
        let path = Path::new("product/typing/a.md");
        if typing && ms % 300 == 50 {
            self.scheduler.edited(path);
            self.edits.push(target);
        }
        for (due, reason) in self.scheduler.due(target) {
            assert_eq!(due, path, "only a.md was edited");
            let first_unwritten = self
                .edits
                .iter()
                .copied()
                .find(|edit| self.last_take.is_none_or(|take| *edit > take))
                .expect("a write is due only with an unwritten edit");
            let hash = "h".to_owned();
            self.scheduler
                .written(path, &WriteOutcome::Written { hash }, target);
            self.writes
                .push((target - self.start, reason, target - first_unwritten));
            self.last_take = Some(target);
        }
    }
}

#[test]
fn continuous_typing_is_written_every_two_seconds() {
    let clock = Clock::new();
    let mut sim = Typing {
        scheduler: WriteScheduler::new(clock.source()),
        start: clock.now(),
        clock,
        last_take: None,
        edits: Vec::new(),
        writes: Vec::new(),
    };
    let mut ms = sim.type_through_four_writes();
    let typed = sim.writes.clone();
    assert_eq!(typed.len(), 4, "writes while typing: {typed:?}");
    for (at, reason, since_first) in &typed {
        assert_eq!(*reason, WriteReason::Interval, "write at {at:?}: {typed:?}");
        assert!(
            *since_first >= Duration::from_millis(1900)
                && *since_first <= Duration::from_millis(2100),
            "write at {at:?} came {since_first:?} after its first unwritten edit: {typed:?}"
        );
    }
    let last_edit = *sim.edits.last().expect("edits") - sim.start;
    while ms <= last_edit.as_millis() as u64 + 3000 {
        sim.step(ms, false);
        ms += 50;
    }
    let tail = &sim.writes[4..];
    let [(at, reason, _)] = tail else {
        panic!("expected one write after typing stopped, got {tail:?}");
    };
    // When both rules fall due together, the quiet period names the write: Pause.
    assert_eq!(*reason, WriteReason::Pause, "{tail:?}");
    let quiet = *at - last_edit;
    assert!(
        quiet >= Duration::from_millis(1900) && quiet <= Duration::from_millis(2100),
        "the pause write came {quiet:?} after the last edit"
    );
}

#[test]
fn failed_write_keeps_edits_and_retries() {
    const A: &str = "product/fail/a.md";
    let dir = tree(&[(A, b"hello\n")]);
    let clock = Clock::new();
    let (docs, taps, writer) = live(&dir, &clock);
    let (p, q) = (peer(1, "p"), peer(2, "q"));
    docs.open(&q, A).expect("q opens a.md");
    type_into(&docs, &p, A, 0, "X");
    WriteFault::set(Path::new(A), io::ErrorKind::StorageFull);

    let outcome = docs.write_now(Path::new(A), WriteReason::CtrlS);
    let expected = io::Error::from(io::ErrorKind::StorageFull).to_string();
    match &outcome {
        Ok(WriteOutcome::Failed { reason }) => assert!(
            reason.to_lowercase().contains(&expected.to_lowercase()),
            "the reason {reason:?} does not name {expected:?}"
        ),
        other => panic!("expected Failed, got {other:?}"),
    }
    for who in [&p, &q] {
        let sent = json_sent(&taps, who.conn);
        assert!(
            sent.iter().any(|json| json.contains("cant_write")),
            "{} received no cant_write status: {sent:?}",
            who.person.0
        );
    }
    assert_eq!(
        disk_text(&dir, A),
        "hello\n",
        "a failed write changed the file"
    );

    WriteFault::clear(Path::new(A));
    for _ in 0..2 {
        clock.advance(Duration::from_millis(2500));
        writer.tick();
    }
    assert_eq!(disk_text(&dir, A), "Xhello\n", "the edit was never retried");
}

#[test]
fn shutdown_step_writes_pending_text() {
    const A: &str = "product/shutdown/a.md";
    let dir = tree(&[(A, b"hello\n")]);
    let clock = Clock::new();
    let (docs, _taps, _writer) = live(&dir, &clock);
    type_into(&docs, &peer(1, "p"), A, 0, "X");
    assert_eq!(
        disk_text(&dir, A),
        "hello\n",
        "precondition: nothing written yet"
    );

    let hook = shutdown_hook(&docs);
    (hook.drain)();
    assert_eq!(
        disk_text(&dir, A),
        "Xhello\n",
        "the shutdown step returned before the pending text reached the file"
    );
}

#[test]
fn write_never_overwrites_an_unmerged_disk_change() {
    const A: &str = "product/unmerged/a.md";
    let dir = tree(&[(A, b"base ")]);
    let clock = Clock::new();
    let (docs, _taps, _writer) = live(&dir, &clock);
    type_into(&docs, &peer(1, "p"), A, 0, "P");
    fs::write(dir.path().join("doc").join(A), "base CLAUDE ").expect("change the file");

    let outcome = docs.write_now(Path::new(A), WriteReason::CtrlS);
    assert!(
        matches!(outcome, Ok(WriteOutcome::Written { .. })),
        "expected Written, got {outcome:?}"
    );
    let file = disk_text(&dir, A);
    assert!(file.contains("Pbase"), "p's edit is missing: {file:?}");
    assert!(
        file.contains("CLAUDE"),
        "the disk change was overwritten: {file:?}"
    );
    assert_eq!(docs.text(Path::new(A)).as_deref(), Some(file.as_str()));
}

#[test]
fn crlf_document_writes_back_crlf() {
    const A: &str = "product/crlf/a.md";
    let dir = tree(&[(A, b"one\r\ntwo\r\n")]);
    let clock = Clock::new();
    let (docs, _taps, _writer) = live(&dir, &clock);
    let merger = DiskMerger::for_tests(docs.clone(), Arc::new(TurnFiles::default()));
    type_into(&docs, &peer(1, "p"), A, 0, "X");
    assert_eq!(docs.text(Path::new(A)).as_deref(), Some("Xone\ntwo\n"));

    let outcome = docs.write_now(Path::new(A), WriteReason::CtrlS);
    assert!(
        matches!(outcome, Ok(WriteOutcome::Written { .. })),
        "expected Written, got {outcome:?}"
    );
    assert_eq!(disk(&dir, A), b"Xone\r\ntwo\r\n", "the CRLF style was lost");

    merger.on_batch(&changed(A));
    // The merger may run the batch on its own thread; give it time to act on it.
    thread::sleep(Duration::from_millis(1500));
    assert_eq!(
        docs.text(Path::new(A)).as_deref(),
        Some("Xone\ntwo\n"),
        "the CR bytes of the planner's own write were merged as an edit"
    );
}

#[test]
fn line_ending_change_on_disk_survives_the_next_write() {
    const A: &str = "product/eol/a.md";
    let dir = tree(&[(A, b"one\r\ntwo\r\n")]);
    let clock = Clock::new();
    let (docs, _taps, _writer) = live(&dir, &clock);
    // A first tab opens a.md while it is CRLF, so the live entry remembers CRLF from its open.
    docs.open(&peer(1, "p"), A).expect("p opens a.md");
    fs::write(dir.path().join("doc").join(A), "one\ntwo\n").expect("convert to LF");
    type_into(&docs, &peer(2, "p"), A, 0, "X");

    let outcome = docs.write_now(Path::new(A), WriteReason::CtrlS);
    assert!(
        matches!(outcome, Ok(WriteOutcome::Written { .. })),
        "expected Written, got {outcome:?}"
    );
    assert_eq!(
        disk(&dir, A),
        b"Xone\ntwo\n",
        "the write reverted the line-ending conversion made on disk"
    );
}

#[test]
fn failed_last_close_write_keeps_the_document() {
    const A: &str = "product/lastclose/a.md";
    let dir = tree(&[(A, b"hello\n")]);
    let clock = Clock::new();
    let (docs, _taps, writer) = live(&dir, &clock);
    let p = peer(1, "p");
    let channel = type_into(&docs, &p, A, 0, "kept");
    WriteFault::set(Path::new(A), io::ErrorKind::StorageFull);

    docs.close(&p, channel);
    let retained = docs.text(Path::new(A));
    assert!(
        retained
            .as_deref()
            .is_some_and(|text| text.contains("kept")),
        "the last close dropped the unwritten text: {retained:?}"
    );
    assert_eq!(
        disk_text(&dir, A),
        "hello\n",
        "precondition: the write failed"
    );

    WriteFault::clear(Path::new(A));
    for _ in 0..2 {
        clock.advance(Duration::from_millis(2500));
        writer.tick();
    }
    assert_eq!(
        disk_text(&dir, A),
        "kepthello\n",
        "the retained text was never written"
    );
    assert_eq!(
        docs.text(Path::new(A)),
        None,
        "the written, unsubscribed document stayed live"
    );
}
