use super::super::docs::{Peer, Taps, WriteOutcome, WriteReason};
use super::super::write::Writer;
use super::*;
use crate::plan_server::{
    hosted::{access::FeatureRole, identity::PersonId},
    ids::ConnId,
};
use crate::planning::watch::Batch;
use std::{
    fs,
    sync::Barrier,
    thread,
    time::{Duration, Instant},
};
use tempfile::TempDir;

const A: &str = "product/f/a.md";
const B: &str = "product/f/b.md";
const C: &str = "product/f/c.md";

struct Fixture {
    dir: TempDir,
    merger: Arc<DiskMerger>,
    taps: Arc<Taps>,
    peer: Peer,
}

impl Fixture {
    fn new(text: &str) -> Self {
        let dir = TempDir::new().unwrap();
        fs::create_dir_all(dir.path().join("doc/product/f")).unwrap();
        fs::write(dir.path().join("doc").join(A), text).unwrap();
        let (docs, taps) =
            LiveDocs::tapped_for_tests(dir.path(), Arc::new(|_, _| Some(FeatureRole::Editor)));
        let merger = DiskMerger::for_tests(docs, Arc::default());
        let peer = Peer {
            conn: ConnId(1),
            person: PersonId("typist".into()),
        };
        Self {
            dir,
            merger,
            taps,
            peer,
        }
    }

    fn file(&self, path: &str) -> PathBuf {
        self.dir.path().join("doc").join(path)
    }

    fn change(&self, text: &str) {
        fs::write(self.file(A), text).unwrap();
    }

    fn batch(&self) {
        self.merger.on_batch(&Batch {
            changed: vec![A.into()],
            ..Default::default()
        });
    }

    fn edit(&self, text: &str) {
        self.merger.docs.open(&self.peer, A).unwrap();
        self.merger
            .docs
            .apply_as(Path::new(A), Author::Person(self.peer.person.clone()), text)
            .unwrap();
    }
}

#[test]
fn test_open_after_removed_file_returns_uses_fresh_text() {
    let f = Fixture::new("one");
    let old = f.merger.docs.open(&f.peer, A).unwrap();
    fs::remove_file(f.file(A)).unwrap();
    f.merger.on_batch(&Batch {
        removed: vec![A.into()],
        ..Default::default()
    });
    f.change("different");
    f.merger.on_batch(&Batch {
        added: vec![A.into()],
        ..Default::default()
    });
    let new = f.merger.docs.open(&f.peer, A).unwrap();
    assert_ne!(old.incarnation, new.incarnation);
    assert_eq!(
        f.merger.docs.text(Path::new(A)).as_deref(),
        Some("different")
    );
    f.merger.docs.close(&f.peer, old.channel);
    assert_eq!(f.merger.docs.subscribers(Path::new(A)).len(), 1);
}

#[test]
fn test_checkout_rewrite_keeps_unwritten_text_and_before_version() {
    let f = Fixture::new("Header\nFirst section\nSecond section\n");
    let before = "My note\nHeader\nFirst section\nSecond section\n";
    f.edit(before);
    f.change("Header\nA replacement chapter\nWith another ending\n");
    f.batch();
    let after = f.merger.docs.text(Path::new(A)).unwrap();
    assert!(after.contains("My note") && after.contains("replacement chapter"));
    assert!(f
        .taps
        .events()
        .iter()
        .any(|e| matches!(e, LiveEvent::BeforeMerge { text, .. } if &**text == before)));
}

#[test]
fn test_two_batches_racing_a_write_merge_disk_once() {
    let f = Fixture::new("base\n");
    let docs = &f.merger.docs;
    docs.set_writer(Writer::for_tests(docs.clone(), Arc::new(Instant::now)));
    f.edit("mine\nbase\n");
    f.change("base\ntheirs\n");
    let start = Barrier::new(3);
    thread::scope(|s| {
        for _ in 0..2 {
            s.spawn(|| {
                start.wait();
                f.batch();
            });
        }
        start.wait();
        let outcome = docs.write_now(Path::new(A), WriteReason::CtrlS).unwrap();
        assert!(matches!(outcome, WriteOutcome::Written { .. }));
    });
    assert_eq!(
        fs::read_to_string(f.file(A)).unwrap(),
        "mine\nbase\ntheirs\n"
    );
    assert_eq!(
        f.taps
            .events()
            .iter()
            .filter(|e| matches!(e, LiveEvent::Merged { .. }))
            .count(),
        1
    );
}

#[test]
fn test_batch_attributes_change_to_late_tool_row() {
    let f = Fixture::new("one");
    let turns = &f.merger.turns;
    turns.begin("s/t", "s", None);
    f.change("two");
    thread::scope(|s| {
        s.spawn(|| {
            thread::sleep(Duration::from_millis(40));
            turns.named("s/t", Path::new(A));
        });
        f.batch();
    });
    assert!(f.taps.events().iter().any(|e| matches!(e,
        LiveEvent::Merged { author: Author::Claude { turn, .. }, .. } if turn == "s/t"
    )));
    turns.end("s/t");
    assert_eq!(turns.author_for(Path::new(A)), Author::Repository);
}

#[test]
fn test_rename_with_two_equal_candidates_emits_only_removal() {
    let f = Fixture::new("one");
    fs::rename(f.file(A), f.file(B)).unwrap();
    fs::copy(f.file(B), f.file(C)).unwrap();
    f.merger.on_batch(&Batch {
        added: vec![C.into()],
        renamed: vec![(A.into(), B.into())],
        ..Default::default()
    });
    let events = f.taps.events();
    assert!(
        matches!(events.as_slice(), [LiveEvent::Removed { path, last_text, .. }]
        if path == Path::new(A) && &**last_text == "one")
    );
}

#[test]
fn test_two_disk_changes_keep_unwritten_typing() {
    let f = Fixture::new("header\nbody\n");
    let path = Path::new(A);
    f.edit("typed\nheader\nbody\n");
    for tail in ["first", "second"] {
        f.change(&format!("header\nbody\n{tail}\n"));
        f.merger.merge_now(path).unwrap();
        assert_eq!(
            f.merger.docs.text(path).unwrap(),
            format!("typed\nheader\nbody\n{tail}\n")
        );
    }
}

#[test]
fn test_write_now_preserves_external_markdown_line_break() {
    let f = Fixture::new("heading\nbody\n");
    let path = Path::new(A);
    let docs = &f.merger.docs;
    docs.set_writer(Writer::for_tests(docs.clone(), Arc::new(Instant::now)));
    f.edit("heading\nbody\nfooter\n");
    docs.write_now(path, WriteReason::CtrlS).unwrap();
    docs.apply_as(
        path,
        Author::Person(f.peer.person.clone()),
        "typed\nheading\nbody\nfooter\n",
    )
    .unwrap();
    f.change("heading\r\nbody  \r\nfooter\r\n");
    let outcome = docs.write_now(path, WriteReason::CtrlS).unwrap();
    assert!(matches!(outcome, WriteOutcome::Written { .. }));
    assert_eq!(
        fs::read_to_string(f.file(A)).unwrap(),
        "typed\r\nheading\r\nbody  \r\nfooter\r\n"
    );
}

#[test]
fn test_external_revert_after_reopen_before_watcher() {
    let f = Fixture::new("base\n");
    let path = Path::new(A);
    let docs = &f.merger.docs;
    let opened = docs.open(&f.peer, A).unwrap();
    docs.apply_as(path, Author::Person(f.peer.person.clone()), "W")
        .unwrap();
    docs.close(&f.peer, opened.channel);
    assert_eq!(fs::read_to_string(f.file(A)).unwrap(), "W");
    f.change("C");
    docs.open(&f.peer, A).unwrap();
    assert!(!docs.is_written_hash(path, &super::super::docs::disk_io::revision("W")));
    f.batch();
    f.change("W");
    f.batch();
    assert_eq!(docs.text(path).as_deref(), Some("W"));
}

#[test]
fn test_batch_after_panicking_writer_processes_next_change() {
    struct PanicWriter;
    impl super::super::docs::DocWriter for PanicWriter {
        fn edited(&self, _: &Path) {
            panic!("injected panic");
        }
        fn last_close(&self, _: &Path) -> bool {
            false
        }
        fn write_now(&self, _: &Path, _: WriteReason) -> WriteOutcome {
            unreachable!()
        }
    }
    let f = Fixture::new("base\n");
    f.edit("typed\nbase\n");
    f.merger.docs.set_writer(Arc::new(PanicWriter));
    f.change("base\none\n");
    f.batch();
    f.merger.docs.clear_writer();
    f.change("base\ntwo\n");
    f.batch();
    assert_eq!(
        f.merger.docs.text(Path::new(A)).as_deref(),
        Some("typed\nbase\ntwo\n")
    );
}

#[test]
fn test_synced_watcher_batch_forgets_previous_write() {
    let f = Fixture::new("base\n");
    let path = Path::new(A);
    let docs = &f.merger.docs;
    f.edit("W");
    docs.write_now(path, WriteReason::CtrlS).unwrap();
    f.change("C");
    docs.merge_from_disk(path, "C", Author::Repository).unwrap();
    f.batch();
    f.change("W");
    f.batch();
    assert_eq!(docs.text(path).as_deref(), Some("W"));
}

#[test]
fn test_batch_panic_on_one_path_still_merges_later_paths() {
    struct PanicOnA;
    impl super::super::docs::DocWriter for PanicOnA {
        fn edited(&self, path: &Path) {
            assert_ne!(path, Path::new(A), "injected panic");
        }
        fn last_close(&self, _: &Path) -> bool {
            false
        }
        fn write_now(&self, _: &Path, _: WriteReason) -> WriteOutcome {
            WriteOutcome::Unchanged
        }
    }
    let f = Fixture::new("base\n");
    let docs = &f.merger.docs;
    fs::write(f.file(B), "base\n").unwrap();
    f.edit("typed\nbase\n");
    docs.open(&f.peer, B).unwrap();
    docs.apply_as(Path::new(B), Author::Repository, "typed\nbase\n")
        .unwrap();
    docs.set_writer(Arc::new(PanicOnA));
    f.change("base\none\n");
    fs::write(f.file(B), "base\ntwo\n").unwrap();
    f.merger.on_batch(&Batch {
        changed: vec![A.into(), B.into()],
        ..Default::default()
    });
    docs.clear_writer();
    assert_eq!(
        docs.text(Path::new(B)).as_deref(),
        Some("typed\nbase\ntwo\n")
    );
}
