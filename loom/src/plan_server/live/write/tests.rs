use super::*;
use crate::plan_server::context::{BindInfo, PlanContext};
use crate::plan_server::hosted::{access::FeatureRole, identity::PersonId};
use crate::plan_server::ids::ConnId;
use crate::plan_server::live::{author::Author, docs::Peer};
use crate::plan_server::{files, prereq::ReadOnly, watch};
use std::fs;
use std::time::Duration;
use tempfile::TempDir;

fn fixture(relative: &str) -> (TempDir, Arc<LiveDocs>) {
    let dir = TempDir::new().unwrap();
    fs::create_dir_all(dir.path().join("doc/product")).unwrap();
    fs::write(dir.path().join("doc/product/index.md"), "# Demo\n").unwrap();
    let file = dir.path().join("doc").join(relative);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, "# Draft\n").unwrap();
    let docs = LiveDocs::for_tests(dir.path(), Arc::new(|_, _| Some(FeatureRole::Editor)));
    let peer = Peer {
        conn: ConnId(1),
        person: PersonId("author".into()),
    };
    docs.open(&peer, relative).expect("open fixture");
    (dir, docs)
}

#[test]
fn test_write_scheduler_preserves_edits_after_take_and_delays_retries() {
    let start = Instant::now();
    let clock = Arc::new(Mutex::new(start));
    let now = clock.clone();
    let scheduler = WriteScheduler::new(Arc::new(move || *lock(&now)));
    let path = Path::new("product/test/notes.md");
    scheduler.edited(path);
    *lock(&clock) += Duration::from_secs(1);
    scheduler.edited(path);
    scheduler.written(
        path,
        &WriteOutcome::Written {
            hash: "first".into(),
        },
        start,
    );
    assert!(scheduler.due(start + PERIOD).is_empty());
    let due = *lock(&clock) + PERIOD;
    assert_eq!(scheduler.due(due), vec![(path.into(), WriteReason::Pause)]);
    *lock(&clock) = due;
    scheduler.written(path, &timed_out(), due);
    assert!(scheduler
        .due(due + PERIOD - Duration::from_millis(1))
        .is_empty());
    assert_eq!(
        scheduler.due(due + PERIOD),
        vec![(path.into(), WriteReason::Pause)]
    );
    scheduler.forget(path);
    scheduler.written(path, &timed_out(), due);
    assert!(scheduler.due(due + PERIOD).is_empty());
}

#[test]
fn test_write_now_times_out_while_disk_is_busy_and_finishes_after_release() {
    let relative = "product/busy/notes.md";
    let path = Path::new(relative);
    let (dir, docs) = fixture(relative);
    let merger = DiskMerger::for_tests(docs.clone(), Arc::default());
    let writer = Writer::new(docs.clone(), merger);
    docs.set_writer(writer.clone());
    docs.apply_as(path, Author::Repository, "pending").unwrap();
    docs.with_disk_lock(path, || {
        assert_eq!(writer.write_now(path, WriteReason::BeforeTurn), timed_out());
        assert_eq!(writer.write_now(path, WriteReason::CtrlS), timed_out());
        assert_eq!(
            fs::read_to_string(dir.path().join("doc").join(path)).unwrap(),
            "# Draft\n"
        );
    });
    assert_eq!(
        writer.write_now(path, WriteReason::CtrlS),
        WriteOutcome::Unchanged
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("doc").join(path)).unwrap(),
        "pending"
    );
    docs.clear_writer();
}

#[test]
fn test_own_plan_write_reaches_validation_through_watcher() {
    let relative = "plans/PLAN-review.md";
    let path = Path::new(relative);
    let repo_path = Path::new("doc").join(path);
    let (dir, docs) = fixture(relative);
    let ctx = Arc::new(
        PlanContext::new(
            dir.path().into(),
            ReadOnly::from_problems(Vec::new()),
            BindInfo::new(([127, 0, 0, 1], 0).into(), "test"),
            Default::default(),
        )
        .unwrap(),
    );
    files::install(&ctx);
    ctx.stop_workers().unwrap(); // Join startup validation before taking the baseline.
    let cache = ctx.services().validation();
    assert!(cache.view(&repo_path).unwrap().valid);
    let mut watcher = watch::baseline(dir.path().into(), ctx.own_writes().clone());
    docs.set_writer(Writer::for_tests(docs.clone(), Arc::new(Instant::now)));
    let invalid =
        "# Draft\n<!-- loom METADATA -->\n```yaml\nloom: [\n```\n<!-- END loom METADATA -->\n";
    docs.apply_as(path, Author::Repository, invalid).unwrap();
    let outcome = docs.write_now(path, WriteReason::CtrlS).unwrap();
    assert!(matches!(outcome, WriteOutcome::Written { .. }));
    assert!(watcher.poll().unwrap().is_none());
    let batch = watcher.poll().unwrap().expect("writer's changed document");
    assert!(batch.changed.contains(&repo_path));
    watch::apply_batch(&ctx, &batch);
    assert!(!cache.view(&repo_path).unwrap().valid);
}

struct BlockedWriter {
    release: Mutex<mpsc::Receiver<()>>,
    written: mpsc::Sender<PathBuf>,
}

impl DocWriter for BlockedWriter {
    fn edited(&self, _: &Path) {}

    fn write_now(&self, path: &Path, _: WriteReason) -> WriteOutcome {
        let _ = lock(&self.release).recv_timeout(Duration::from_secs(8));
        self.written.send(path.into()).unwrap();
        WriteOutcome::Written {
            hash: "written".into(),
        }
    }

    fn last_close(&self, _: &Path) -> bool {
        true
    }
}

#[test]
fn test_write_feature_returns_at_one_deadline_and_completes_the_batch() {
    let a = "product/batch/a.md";
    let b = "product/batch/b.md";
    let (dir, docs) = fixture(a);
    fs::write(dir.path().join("doc").join(b), "second").unwrap();
    let peer = Peer {
        conn: ConnId(2),
        person: PersonId("author".into()),
    };
    docs.open(&peer, b).expect("open second document");
    let (release, wait) = mpsc::channel();
    let (written, results) = mpsc::channel();
    docs.set_writer(Arc::new(BlockedWriter {
        release: Mutex::new(wait),
        written,
    }));
    let start = Instant::now();
    let outcomes = docs.write_feature("batch", WriteReason::BeforeTurn);
    assert!(
        start.elapsed() < PERIOD + Duration::from_secs(1),
        "per-path timeout accumulated"
    );
    assert_eq!(outcomes.len(), 2);
    assert!(outcomes.iter().all(|(_, outcome)| outcome == &timed_out()));
    drop(release);
    let mut paths: Vec<_> = (0..2)
        .map(|_| results.recv_timeout(PERIOD).unwrap())
        .collect();
    paths.sort();
    assert_eq!(paths, [PathBuf::from(a), PathBuf::from(b)]);
}

#[test]
fn test_tick_retries_due_write_after_merge_panics() {
    let relative = "product/panic/notes.md";
    let path = Path::new(relative);
    let (dir, docs) = fixture(relative);
    let now = Arc::new(Mutex::new(Instant::now()));
    let clock = now.clone();
    let merger = DiskMerger::for_tests(docs.clone(), Arc::default());
    let first = AtomicBool::new(true);
    let writer = Writer::build(
        &docs,
        Arc::new(move || *lock(&clock)),
        Box::new(move |path| {
            assert!(!first.swap(false, Ordering::SeqCst), "injected panic");
            merger.merge_now(path)
        }),
        true,
    );
    docs.set_writer(writer.clone());
    docs.apply_as(path, Author::Repository, "typed\n# Draft\n")
        .unwrap();
    let file = dir.path().join("doc").join(path);
    fs::write(&file, "# Draft\noutside\n").unwrap();
    *lock(&now) += PERIOD;
    writer.tick();
    writer.tick();
    assert_eq!(
        fs::read_to_string(file).unwrap(),
        "typed\n# Draft\noutside\n"
    );
}

#[test]
fn test_tick_rebuilds_large_idle_document_under_new_incarnation() {
    let relative = "product/rebuild/notes.md";
    let path = Path::new(relative);
    let (dir, docs) = fixture(relative);
    let peer = Peer {
        conn: ConnId(2),
        person: PersonId("author".into()),
    };
    let first = docs.open(&peer, relative).expect("open");
    let writer = Writer::for_tests(docs.clone(), Arc::new(Instant::now));
    docs.set_writer(writer.clone());
    docs.apply_as(path, Author::Repository, "typed\n# Draft\n")
        .unwrap();
    writer.set_rebuild_limits(0, Duration::ZERO);
    writer.tick();
    let reopened = docs.open(&peer, relative).expect("reopen");
    assert_ne!(reopened.incarnation, first.incarnation);
    assert_eq!(docs.text(path).as_deref(), Some("typed\n# Draft\n"));
    assert_eq!(
        fs::read_to_string(dir.path().join("doc").join(path)).unwrap(),
        "typed\n# Draft\n"
    );
    docs.clear_writer();
}

#[test]
fn test_failed_write_reason_names_no_path() {
    use std::os::unix::fs::PermissionsExt;
    let relative = "product/denied/notes.md";
    let path = Path::new(relative);
    let (dir, docs) = fixture(relative);
    docs.set_writer(Writer::for_tests(docs.clone(), Arc::new(Instant::now)));
    docs.apply_as(path, Author::Repository, "typed\n").unwrap();
    let parent = dir.path().join("doc/product/denied");
    fs::set_permissions(&parent, fs::Permissions::from_mode(0o555)).unwrap();
    let outcome = docs.write_now(path, WriteReason::CtrlS);
    fs::set_permissions(&parent, fs::Permissions::from_mode(0o755)).unwrap();
    docs.clear_writer();
    let Ok(WriteOutcome::Failed { reason }) = outcome else {
        panic!("expected a failed write, got {outcome:?}");
    };
    assert!(
        !reason.contains('/'),
        "client reason names a path: {reason}"
    );
    let denied = std::io::Error::from(std::io::ErrorKind::PermissionDenied).to_string();
    assert_eq!(reason, denied);
}
