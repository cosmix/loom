use std::fs::{self, File};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use tempfile::TempDir;

use super::{describe, newest_mtime, newest_mtime_under, IdleClock, MtimeWatch, StepStalled};

const LIMIT: Duration = Duration::from_secs(10);

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// Creates `path` (and its parents) with the given modification time.
fn file_at(path: &Path, modified: SystemTime) -> PathBuf {
    fs::create_dir_all(path.parent().expect("parent")).expect("create parents");
    File::create(path)
        .expect("create file")
        .set_modified(modified)
        .expect("set file mtime");
    path.to_path_buf()
}

fn set_dir_mtime(dir: &Path, modified: SystemTime) {
    File::open(dir)
        .expect("open dir")
        .set_modified(modified)
        .expect("set dir mtime");
}

/// A scan start one hour back and a time well after it, both on whole seconds.
fn since_and_fresh() -> (SystemTime, SystemTime) {
    let epoch_secs = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .expect("clock after epoch")
        .as_secs();
    let now = SystemTime::UNIX_EPOCH + secs(epoch_secs);
    (now - secs(3600), now - secs(60))
}

#[test]
fn progress_resets_idle() {
    let start = Instant::now();
    let mut clock = IdleClock::new(LIMIT, start);
    assert_eq!(clock.idle(start + secs(4)), secs(4));
    clock.progress(start + secs(4));
    assert_eq!(clock.idle(start + secs(7)), secs(3));
}

#[test]
fn progress_never_moves_backwards() {
    let start = Instant::now();
    let mut clock = IdleClock::new(LIMIT, start);
    clock.progress(start + secs(8));
    clock.progress(start + secs(2));
    assert_eq!(clock.idle(start + secs(9)), secs(1));
    assert_eq!(clock.idle(start), Duration::ZERO);
}

#[test]
fn a_paused_clock_is_idle_for_zero_and_never_expires() {
    let start = Instant::now();
    let mut clock = IdleClock::new(LIMIT, start);
    clock.pause();
    assert_eq!(clock.idle(start + secs(100)), Duration::ZERO);
    assert!(!clock.expired(start + secs(100)));
}

#[test]
fn resume_counts_from_the_resume_instant() {
    let start = Instant::now();
    let mut clock = IdleClock::new(LIMIT, start);
    clock.pause();
    clock.resume(start + secs(100));
    assert_eq!(clock.idle(start + secs(103)), secs(3));
    assert!(!clock.expired(start + secs(109)));
    assert!(clock.expired(start + secs(110)));
}

#[test]
fn expires_exactly_at_the_limit() {
    let start = Instant::now();
    let clock = IdleClock::new(LIMIT, start);
    assert!(!clock.expired(start + LIMIT - Duration::from_nanos(1)));
    assert!(clock.expired(start + LIMIT));
}

#[test]
fn watch_advances_only_on_a_later_value() {
    let (earlier, later) = since_and_fresh();
    let mut watch = MtimeWatch::new();
    assert!(!watch.advanced(None));
    assert!(watch.advanced(Some(earlier)));
    assert!(!watch.advanced(Some(earlier)));
    assert!(watch.advanced(Some(later)));
    assert!(!watch.advanced(Some(earlier)));
    assert!(!watch.advanced(None));
}

#[test]
fn newest_mtime_counts_regular_files_only() {
    let temp = TempDir::new().expect("temp dir");
    let (since, fresh) = since_and_fresh();
    let old = file_at(&temp.path().join("old.log"), since);
    let target = file_at(&temp.path().join("target.log"), fresh);
    let link = temp.path().join("link.log");
    symlink(&target, &link).expect("symlink");
    let missing = temp.path().join("missing.log");

    let paths = [
        old.as_path(),
        link.as_path(),
        missing.as_path(),
        temp.path(),
    ];
    assert_eq!(newest_mtime(paths), Some(since));
    assert_eq!(newest_mtime([target.as_path()]), Some(fresh));
    assert_eq!(newest_mtime([missing.as_path()]), None);
}

#[test]
fn scan_counts_main_and_subagent_transcripts() {
    let temp = TempDir::new().expect("temp dir");
    let (since, fresh) = since_and_fresh();
    file_at(&temp.path().join("s.jsonl"), fresh);
    assert_eq!(newest_mtime_under(temp.path(), since), Some(fresh));

    let newer = fresh + secs(1);
    file_at(&temp.path().join("s/subagents/agent-x.jsonl"), newer);
    assert_eq!(newest_mtime_under(temp.path(), since), Some(newer));
}

#[test]
fn scan_ignores_other_extensions_stale_files_and_excess_depth() {
    let temp = TempDir::new().expect("temp dir");
    let (since, fresh) = since_and_fresh();
    file_at(&temp.path().join("notes.txt"), fresh);
    file_at(&temp.path().join("stale.jsonl"), since - secs(1));
    file_at(&temp.path().join("a/b/c/deep.jsonl"), fresh);
    assert_eq!(newest_mtime_under(temp.path(), since), None);
    assert_eq!(newest_mtime_under(&temp.path().join("absent"), since), None);
}

#[test]
fn scan_does_not_enter_a_stale_subdirectory() {
    let temp = TempDir::new().expect("temp dir");
    let (since, fresh) = since_and_fresh();
    let session = temp.path().join("session");
    file_at(&session.join("fresh.jsonl"), fresh);
    set_dir_mtime(&session, since - secs(1));
    assert_eq!(newest_mtime_under(temp.path(), since), None);
}

#[test]
fn scan_enters_the_stale_directory_of_a_resumed_session() {
    let temp = TempDir::new().expect("temp dir");
    let (since, fresh) = since_and_fresh();
    file_at(&temp.path().join("session.jsonl"), fresh);
    let session = temp.path().join("session");
    let newer = fresh + secs(1);
    file_at(&session.join("subagents/agent-x.jsonl"), newer);
    set_dir_mtime(&session.join("subagents"), since - secs(1));
    set_dir_mtime(&session, since - secs(1));
    assert_eq!(newest_mtime_under(temp.path(), since), Some(newer));
}

#[test]
fn scan_does_not_follow_symlinks() {
    let temp = TempDir::new().expect("temp dir");
    let outside = TempDir::new().expect("outside dir");
    let (since, fresh) = since_and_fresh();
    let target = file_at(&outside.path().join("t.jsonl"), fresh);
    symlink(&target, temp.path().join("file-link.jsonl")).expect("file symlink");
    symlink(outside.path(), temp.path().join("dir-link")).expect("dir symlink");
    assert_eq!(newest_mtime_under(temp.path(), since), None);
}

#[test]
fn scan_of_many_stale_files_is_quick() {
    let temp = TempDir::new().expect("temp dir");
    let (since, _) = since_and_fresh();
    for n in 0..2_000 {
        file_at(&temp.path().join(format!("{n}.jsonl")), since - secs(1));
    }
    let started = Instant::now();
    assert_eq!(newest_mtime_under(temp.path(), since), None);
    // A bound for growth (a stat per file becoming a read per file), not for
    // speed: 2000 stats take milliseconds.
    assert!(started.elapsed() < secs(5), "took {:?}", started.elapsed());
}

#[test]
fn describe_uses_whole_minutes_or_seconds() {
    assert_eq!(describe(secs(1)), "1 second");
    assert_eq!(describe(secs(90)), "90 seconds");
    assert_eq!(describe(secs(60)), "1 minute");
    assert_eq!(describe(secs(1800)), "30 minutes");
}

#[test]
fn stalled_error_names_the_step_bound_and_key() {
    let error = StepStalled {
        step: "the claude session".into(),
        idle: secs(1800),
    };
    assert_eq!(
        error.to_string(),
        "the claude session made no progress for 30 minutes (pressure.step_timeout_secs); \
         it was stopped"
    );
}
