use std::fs::{File, FileTimes};
use std::os::unix::fs::symlink;
use std::time::{Duration, Instant, SystemTime};

use super::*;

struct Fixture {
    work: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        Self {
            work: tempfile::tempdir().unwrap(),
        }
    }

    fn ctx(&self, extra: &[(&str, &str)]) -> Context<'static> {
        let mut vars = vec![
            ("LOOM_WORK_DIR", self.work.path().to_str().unwrap()),
            ("LOOM_STAGE_ID", "build-api"),
            ("LOOM_SESSION_ID", "session-123"),
        ];
        vars.extend_from_slice(extra);
        Context::for_test(&vars, json!({})).with_subagent(false)
    }

    fn file(&self) -> std::path::PathBuf {
        self.work.path().join("heartbeat/build-api.json")
    }

    fn lock(&self) -> std::path::PathBuf {
        self.file().with_extension("json.lock")
    }

    fn seed(&self, value: &Value) {
        fs::create_dir_all(self.file().parent().unwrap()).unwrap();
        fs::write(self.file(), value.to_string()).unwrap();
    }

    fn assign(&self, name: &str, session: &str) {
        let stages = self.work.path().join("stages");
        fs::create_dir_all(&stages).unwrap();
        fs::write(stages.join(name), format!("---\nsession: {session}\n---\n")).unwrap();
    }

    fn read(&self) -> Value {
        serde_json::from_slice(&fs::read(self.file()).unwrap()).unwrap()
    }
}

#[test]
fn writes_progress_and_preserves_context_in_the_shell_file() {
    let fixture = Fixture::new();
    fixture.seed(&json!({
        "session_id":"session-123", "last_tool":"Read", "context_tokens":"004242",
        "transcript_path":"/t.jsonl", "timestamp":"2000-01-01T10:00:00.000Z",
    }));
    write_completion(&fixture.ctx(&[]));
    let heartbeat = fixture.read();
    let timestamp = heartbeat["timestamp"].as_str().unwrap();
    chrono::NaiveDateTime::parse_from_str(timestamp, "%Y-%m-%dT%H:%M:%S.000Z").unwrap();
    assert_ne!(timestamp, "2000-01-01T10:00:00.000Z");
    assert_eq!(
        heartbeat,
        json!({
            "stage_id":"build-api","session_id":"session-123","activity":COMPLETION_ACTIVITY,
            "timestamp":timestamp,"progress_at":timestamp,"activity_kind":"progress",
            "context_tokens":4242,"transcript_path":"/t.jsonl","last_tool":"Bash","subagent":false,
        })
    );
    assert_eq!(mode(&fixture.file()), 0o600);
    assert_eq!(mode(fixture.file().parent().unwrap()), 0o700);
    assert!(!fixture.lock().exists());
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[test]
fn context_tokens_and_transcript_follow_the_shell_nullable_shape() {
    let fixture = Fixture::new();
    for invalid in [json!(-1), json!(1.5), json!("1e3"), json!(""), json!(null)] {
        fixture.seed(&json!({"context_tokens":invalid, "transcript_path":""}));
        write_completion(&fixture.ctx(&[]));
        assert_eq!(fixture.read()["context_tokens"], Value::Null);
        assert_eq!(fixture.read()["transcript_path"], Value::Null);
    }
    fixture.seed(&json!({"context_tokens":23,"transcript_path":"/a\"b.jsonl"}));
    write_completion(&fixture.ctx(&[]));
    assert_eq!(fixture.read()["context_tokens"], 23);
    assert_eq!(fixture.read()["transcript_path"], "/a\"b.jsonl");
}

#[test]
fn stage_assignment_precedes_existing_heartbeat_owner_and_ambiguity_refuses() {
    let fixture = Fixture::new();
    let prior = json!({"session_id":"successor"});
    fixture.seed(&prior);
    write_completion(&fixture.ctx(&[]));
    assert_eq!(fixture.read(), prior);
    fixture.assign("01-build-api.md", "session-123");
    write_completion(&fixture.ctx(&[]));
    assert_eq!(fixture.read()["activity"], COMPLETION_ACTIVITY);
    fixture.seed(&prior);
    fixture.assign("02-build-api.md", "session-123");
    write_completion(&fixture.ctx(&[]));
    assert_eq!(fixture.read(), prior);
}

#[test]
fn stale_session_cannot_claim_stage_even_without_a_heartbeat() {
    let fixture = Fixture::new();
    fixture.assign("build-api.md", "new.session");
    write_completion(&fixture.ctx(&[]));
    assert!(!fixture.file().exists());
    fixture.assign("build-api.md", "invalid owner");
    fixture.seed(&json!({"session_id":"successor"}));
    write_completion(&fixture.ctx(&[]));
    assert_eq!(fixture.read()["session_id"], "successor");
}

#[test]
fn adjudication_owns_its_separate_heartbeat() {
    let fixture = Fixture::new();
    let prior = json!({"session_id":"successor"});
    fixture.assign("build-api.md", "successor");
    fixture.seed(&prior);
    let adjudication = fixture.file().with_extension("adjudication.json");
    fs::write(&adjudication, prior.to_string()).unwrap();
    write_completion(
        &fixture
            .ctx(&[("LOOM_SESSION_TYPE", "adjudication")])
            .with_subagent(true),
    );
    assert_eq!(fixture.read(), prior);
    let data: Value = serde_json::from_slice(&fs::read(adjudication).unwrap()).unwrap();
    assert_eq!(data["session_id"], "session-123");
    assert_eq!(data["subagent"], true);
}

#[test]
fn refuses_a_symlinked_heartbeat() {
    let fixture = Fixture::new();
    let outside = fixture.work.path().join("outside");
    fs::write(&outside, "unchanged").unwrap();
    fs::create_dir(fixture.file().parent().unwrap()).unwrap();
    symlink(&outside, fixture.file()).unwrap();
    write_completion(&fixture.ctx(&[]));
    assert_eq!(fs::read_to_string(outside).unwrap(), "unchanged");
    assert!(is_symlink(&fixture.file()));
    assert!(atomic_write(&fixture.file(), &json!({})).is_err());
    assert!(!fixture.lock().exists());
}

#[test]
fn held_shell_lock_causes_the_write_to_time_out() {
    let fixture = Fixture::new();
    let prior = json!({"session_id":"session-123"});
    fixture.seed(&prior);
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let owner = fixture
        .lock()
        .join(format!("owner.{}.{now}.123", std::process::id()));
    fs::create_dir_all(&owner).unwrap();
    let started = Instant::now();
    write_completion(&fixture.ctx(&[]));
    assert!(started.elapsed() >= Duration::from_secs(2));
    assert_eq!(fixture.read(), prior);
    assert!(owner.is_dir());
}

#[test]
fn writer_refreshes_after_the_current_owner_releases() {
    let fixture = Fixture::new();
    let prior = json!({"session_id":"session-123", "last_tool":"Read"});
    fixture.seed(&prior);
    let ctx = fixture.ctx(&[]);
    let held = lock::Lock::acquire(&ctx, &fixture.lock()).unwrap();
    std::thread::scope(|scope| {
        let (ready, started) = std::sync::mpsc::channel();
        let subject = &fixture;
        let writer = scope.spawn(move || {
            ready.send(()).unwrap();
            write_completion(&subject.ctx(&[]));
        });
        started.recv().unwrap();
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!(fixture.read(), prior);
        drop(held);
        writer.join().unwrap();
    });
    assert_eq!(fixture.read()["activity"], COMPLETION_ACTIVITY);
    assert!(!fixture.lock().exists());
}

#[test]
fn dead_owner_and_empty_lock_left_by_crash_are_recoverable() {
    let fixture = Fixture::new();
    fs::create_dir_all(fixture.lock().join("owner.2147483647.1.123")).unwrap();
    write_completion(&fixture.ctx(&[]));
    assert_eq!(fixture.read()["activity"], COMPLETION_ACTIVITY);
    assert!(!fixture.lock().exists());
    fs::remove_file(fixture.file()).unwrap();
    fs::create_dir(fixture.lock()).unwrap();
    File::open(fixture.lock())
        .unwrap()
        .set_times(FileTimes::new().set_modified(SystemTime::now() - Duration::from_secs(60)))
        .unwrap();
    write_completion(&fixture.ctx(&[("LOOM_HEARTBEAT_LOCK_STALE_SECONDS", "invalid")]));
    assert_eq!(fixture.read()["activity"], COMPLETION_ACTIVITY);
    assert!(!fixture.lock().exists());
}

#[test]
fn concurrent_refreshes_only_expose_complete_json() {
    let fixture = Fixture::new();
    let contents = json!({"session_id":"session-123","transcript_path":"x".repeat(8192)});
    fixture.seed(&contents);
    std::thread::scope(|scope| {
        let writers: Vec<_> = (0..3)
            .map(|_| {
                scope.spawn(|| {
                    for _ in 0..10 {
                        write_completion(&fixture.ctx(&[]));
                    }
                })
            })
            .collect();
        while writers.iter().any(|writer| !writer.is_finished()) {
            assert_eq!(
                fixture.read()["transcript_path"],
                contents["transcript_path"]
            );
            std::thread::yield_now();
        }
    });
    assert_eq!(fixture.read()["activity"], COMPLETION_ACTIVITY);
    assert!(!fixture.lock().exists());
}
