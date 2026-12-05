use super::*;
use crate::plan_server::wire::live::LiveMessage;
use crate::plan_server::wire::message::PlanMessage;
use anyhow::Result;
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use tempfile::TempDir;
use yrs::Text;

const PATH: &str = "product/f/a.md";

fn fixture(text: &str) -> Result<(TempDir, Arc<LiveDocs>, Arc<Taps>, Peer)> {
    let dir = TempDir::new()?;
    fs::create_dir_all(dir.path().join("doc/product/f"))?;
    fs::write(dir.path().join("doc").join(PATH), text)?;
    let (docs, taps) =
        LiveDocs::tapped_for_tests(dir.path(), Arc::new(|_, _| Some(FeatureRole::Editor)));
    let peer = Peer {
        conn: ConnId(1),
        person: PersonId("writer".into()),
    };
    Ok((dir, docs, taps, peer))
}

fn dirty(docs: &LiveDocs) {
    let entry = docs.entry(Path::new(PATH)).expect("open entry");
    let mut entry = lock(&entry);
    let root = entry.doc.get_or_insert_text("text");
    root.insert(&mut entry.doc.transact_mut(), 0, "x");
    entry.spans[0].len += 1;
    entry.dirty = true;
    entry.seq += 1;
}

#[test]
fn test_open_sends_control_first_and_counts_normalized_bytes() -> Result<()> {
    let (_dir, docs, taps, peer) = fixture("🦦\r\n\né\r")?;
    let opened = docs.open(&peer, PATH).expect("open document");
    let sent = taps.sent(peer.conn);
    assert!(matches!(&sent[0], Sent::Json(PlanMessage::Live(
        LiveMessage::Opened { channel, editable: true, .. })) if *channel == opened.channel));
    assert!(matches!(
        sent.as_slice(),
        [Sent::Json(_), Sent::Binary(_), Sent::Binary(_)]
    ));
    let text = "🦦\n\né\n";
    assert_eq!(docs.text(Path::new(PATH)).as_deref(), Some(text));
    assert_eq!(
        docs.spans(Path::new(PATH)),
        Some(vec![AuthorSpan {
            len: text.len(),
            author: Author::Repository,
        }])
    );
    Ok(())
}

#[test]
fn test_last_close_retains_dirty_entry_on_disk_conflict() -> Result<()> {
    let (dir, docs, _, peer) = fixture("base")?;
    let opened = docs.open(&peer, PATH).expect("open document");
    dirty(&docs);
    let file = dir.path().join("doc").join(PATH);
    fs::write(&file, "external")?;
    docs.connection_gone(peer.conn);
    assert_eq!(docs.text(Path::new(PATH)).as_deref(), Some("xbase"));
    assert_eq!(fs::read_to_string(&file)?, "external");
    let rejoined = docs.open(&peer, PATH).expect("open document");
    assert_eq!(opened.incarnation, rejoined.incarnation);
    fs::write(&file, "base")?;
    docs.close(&peer, rejoined.channel);
    assert!(docs.text(Path::new(PATH)).is_none());
    assert_eq!(fs::read_to_string(&file)?, "xbase");
    Ok(())
}

#[test]
fn test_last_close_listener_can_read_and_panic_is_isolated() -> Result<()> {
    let (dir, docs, taps, peer) = fixture("a\r\nb")?;
    let opened = docs.open(&peer, PATH).expect("open document");
    dirty(&docs);
    let seen = Arc::new(AtomicUsize::new(0));
    let count = seen.clone();
    let reader = Arc::downgrade(&docs);
    docs.events
        .subscribe(Box::new(|_| panic!("subscriber fault")));
    docs.events.subscribe(Box::new(move |_| {
        if reader
            .upgrade()
            .and_then(|d| d.text(Path::new(PATH)))
            .as_deref()
            == Some("xa\nb")
        {
            count.fetch_add(1, Ordering::Relaxed);
        }
    }));
    docs.close(&peer, opened.channel);
    assert_eq!(seen.load(Ordering::Relaxed), 1);
    assert!(matches!(
        taps.events().as_slice(),
        [LiveEvent::Written {
            reason: WriteReason::LastClose,
            ..
        }]
    ));
    assert_eq!(
        fs::read_to_string(dir.path().join("doc").join(PATH))?,
        "xa\r\nb"
    );
    Ok(())
}

#[test]
fn test_authorship_marks_deletion_at_utf8_boundary() {
    let mut spans = vec![AuthorSpan {
        len: "é X".len(),
        author: Author::Repository,
    }];
    let author = Author::Person(PersonId("p".into()));
    let deletion = HunkText {
        old: 2..3,
        new: 2..2,
        removed: " ".into(),
        inserted: "".into(),
    };
    authorship::apply(&mut spans, &[deletion], &author);
    assert_eq!(
        spans,
        [
            AuthorSpan {
                len: 2,
                author: Author::Repository
            },
            AuthorSpan { len: 0, author },
            AuthorSpan {
                len: 1,
                author: Author::Repository
            },
        ]
    );
}

#[test]
fn test_edit_listener_reads_its_open_document() -> Result<()> {
    let (_dir, docs, _, peer) = fixture("before")?;
    docs.open(&peer, PATH).expect("open document");
    let reader = Arc::downgrade(&docs);
    let (seen, received) = std::sync::mpsc::channel();
    docs.subscribe_edits(Box::new(move |batch| {
        let text = reader.upgrade().and_then(|docs| docs.text(&batch.path));
        seen.send(text).expect("edit listener result");
    }));
    docs.apply_as(Path::new(PATH), Author::Person(peer.person), "after")?;
    assert_eq!(
        received
            .recv_timeout(std::time::Duration::from_secs(5))?
            .as_deref(),
        Some("after"),
    );
    Ok(())
}

struct FailingWriter(AtomicUsize);

impl DocWriter for FailingWriter {
    fn edited(&self, _: &Path) {}
    fn write_now(&self, _: &Path, _: WriteReason) -> WriteOutcome {
        WriteOutcome::Failed {
            reason: "disk full".into(),
        }
    }
    fn last_close(&self, _: &Path) -> bool {
        self.0.fetch_add(1, Ordering::Relaxed);
        false
    }
}

#[test]
fn test_last_close_retains_entry_when_installed_writer_fails() -> Result<()> {
    let (_dir, docs, _, peer) = fixture("text")?;
    let writer = Arc::new(FailingWriter(AtomicUsize::new(0)));
    docs.set_writer(writer.clone());
    let first = docs.open(&peer, PATH).expect("open document");
    dirty(&docs);
    docs.close(&peer, first.channel);
    assert_eq!(writer.0.load(Ordering::Relaxed), 1);
    assert_eq!(docs.dirty_paths(), vec![PathBuf::from(PATH)]);
    assert!(docs.viewers(Path::new(PATH)).is_empty());
    let reopened = docs.open(&peer, PATH).expect("reopen retained entry");
    assert_eq!(first.incarnation, reopened.incarnation);
    assert_eq!(docs.text(Path::new(PATH)).as_deref(), Some("xtext"));
    Ok(())
}

#[test]
fn test_mark_removed_forgets_after_unlocking() -> Result<()> {
    struct Writer {
        docs: std::sync::Weak<LiveDocs>,
        forgot: AtomicBool,
    }

    impl DocWriter for Writer {
        fn edited(&self, _: &Path) {}
        fn write_now(&self, _: &Path, _: WriteReason) -> WriteOutcome {
            WriteOutcome::Unchanged
        }
        fn last_close(&self, _: &Path) -> bool {
            true
        }
        fn forget(&self, path: &Path) {
            let docs = self.docs.upgrade().expect("live registry");
            assert!(docs.writer.try_write().is_ok());
            let registry = docs.registry.try_write().expect("registry unlocked");
            let entry = registry.entries.get(path).expect("subscribed entry");
            assert!(entry.try_lock().expect("entry unlocked").removed);
            self.forgot.store(true, Ordering::Relaxed);
        }
    }

    let (_dir, docs, _, peer) = fixture("text")?;
    docs.open(&peer, PATH).expect("open document");
    let writer = Arc::new(Writer {
        docs: Arc::downgrade(&docs),
        forgot: AtomicBool::new(false),
    });
    docs.set_writer(writer.clone());
    assert!(docs.mark_removed(Path::new(PATH)).is_some());
    assert!(writer.forgot.load(Ordering::Relaxed));
    Ok(())
}

fn update_frame(channel: u16, update: Vec<u8>) -> Vec<u8> {
    use crate::plan_server::live::frame::{encode, Kind};
    use yrs::updates::encoder::Encode;
    encode(
        Kind::Sync,
        channel,
        &yrs::sync::SyncMessage::Update(update).encode_v1(),
    )
}

fn encoded_state(doc: &yrs::Doc) -> Vec<u8> {
    doc.transact()
        .encode_state_as_update_v1(&Default::default())
}

fn seeded_client(state: &[u8]) -> Result<yrs::Doc> {
    use yrs::updates::decoder::Decode;
    let client = merge::new_doc("");
    client
        .transact_mut()
        .apply_update(yrs::Update::decode_v1(state)?)?;
    Ok(client)
}

fn assert_invalid_frame(docs: &LiveDocs, peer: &Peer, opened: &Opened, update: Vec<u8>) {
    let outcome = docs.frame(peer, &update_frame(opened.channel, update));
    assert_eq!(
        outcome,
        FrameOutcome::Refused(Refusal {
            reason: "invalid".into()
        })
    );
    let entry = docs
        .entry(Path::new(PATH))
        .expect("original document still open");
    let state = lock(&entry);
    assert_eq!(state.incarnation, opened.incarnation);
    assert_eq!(encoded_state(&state.doc), opened.step2);
    assert!(!state.dirty);
}

#[test]
fn test_frame_refuses_missing_predecessor_before_apply() -> Result<()> {
    let (_dir, docs, _, peer) = fixture("base")?;
    let opened = docs.open(&peer, PATH).expect("open");
    let client = seeded_client(&opened.step2)?;
    let root = client.get_or_insert_text("text");
    root.insert(&mut client.transact_mut(), 0, "missing");
    let mut second = client.transact_mut();
    root.insert(&mut second, 0, "next");
    assert_invalid_frame(&docs, &peer, &opened, second.encode_update_v1());
    Ok(())
}

#[test]
fn test_frame_refuses_embed_before_apply() -> Result<()> {
    let (_dir, docs, _, peer) = fixture("base")?;
    let opened = docs.open(&peer, PATH).expect("open");
    let client = seeded_client(&opened.step2)?;
    let root = client.get_or_insert_text("text");
    let mut txn = client.transact_mut();
    root.insert_embed(&mut txn, 0, yrs::Any::from(1.0));
    assert_invalid_frame(&docs, &peer, &opened, txn.encode_update_v1());
    Ok(())
}

#[test]
fn test_frame_refuses_second_root_before_apply() -> Result<()> {
    let (_dir, docs, _, peer) = fixture("base")?;
    let opened = docs.open(&peer, PATH).expect("open");
    let client = seeded_client(&opened.step2)?;
    let other = client.get_or_insert_text("other");
    let mut txn = client.transact_mut();
    other.insert(&mut txn, 0, "unexpected");
    assert_invalid_frame(&docs, &peer, &opened, txn.encode_update_v1());
    Ok(())
}

#[test]
fn test_frame_attributes_insert_among_identical_characters() -> Result<()> {
    let (_dir, docs, _, peer) = fixture("🦦🦦🦦")?;
    let opened = docs.open(&peer, PATH).expect("open");
    let client = seeded_client(&opened.step2)?;
    let root = client.get_or_insert_text("text");
    let mut txn = client.transact_mut();
    root.insert(&mut txn, 2, "🦦");
    let frame = update_frame(opened.channel, txn.encode_update_v1());
    assert_eq!(docs.frame(&peer, &frame), FrameOutcome::Applied);
    assert_eq!(
        docs.spans(Path::new(PATH)).expect("open"),
        [
            AuthorSpan {
                len: 4,
                author: Author::Repository
            },
            AuthorSpan {
                len: 4,
                author: Author::Person(peer.person)
            },
            AuthorSpan {
                len: 8,
                author: Author::Repository
            },
        ]
    );
    Ok(())
}

#[test]
fn test_frame_coalesces_receipts_at_latest_state_vector() -> Result<()> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use std::time::Duration;
    use yrs::updates::decoder::Decode;

    let (_dir, docs, taps, peer) = fixture("text")?;
    let opened = docs.open(&peer, PATH).expect("open");
    let client = seeded_client(&opened.step2)?;
    let root = client.get_or_insert_text("text");
    for s in ["hello", "world"] {
        let mut txn = client.transact_mut();
        root.insert(&mut txn, 0, s);
        let frame = update_frame(opened.channel, txn.encode_update_v1());
        assert_eq!(docs.frame(&peer, &frame), FrameOutcome::Applied);
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let receipts: Vec<_> = taps
            .sent(peer.conn)
            .into_iter()
            .filter_map(|msg| match msg {
                Sent::Json(PlanMessage::Live(LiveMessage::Ack {
                    channel,
                    state_vector,
                })) if channel == opened.channel => Some(state_vector),
                _ => None,
            })
            .collect();
        if let Some(vector) = receipts.first() {
            assert_eq!(receipts.len(), 1);
            let vector = yrs::StateVector::decode_v1(&STANDARD.decode(vector)?)?;
            assert_eq!(vector, client.transact().state_vector());
            break;
        }
        assert!(Instant::now() < deadline, "timed out waiting for receipt");
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

#[path = "seams_tests.rs"]
mod seams_tests;

#[path = "awareness_tests.rs"]
mod awareness_tests;
#[path = "guard_tests.rs"]
mod guard_tests;
#[path = "sync_regression_tests.rs"]
mod sync_regression_tests;
