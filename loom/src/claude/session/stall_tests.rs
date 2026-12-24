//! The no-progress bound of `run_foreground_with`, driven by `/bin/sh` as a
//! fake Claude with short limits, and the environment of an isolated session.

use super::bound::StepBound;
use super::*;
use nix::sys::signal::kill;
use nix::unistd::Pid;
use std::fs::{File, FileTimes};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tempfile::TempDir;

const LIMIT: Duration = Duration::from_secs(1);
const PROBE: Duration = Duration::from_millis(100);

/// A scratch session: a cwd holding the marker, a transcript directory that
/// exists only when asked for, and a plain file standing in for the tty.
struct Scratch {
    temp: TempDir,
}

impl Scratch {
    fn new() -> Scratch {
        Scratch {
            temp: TempDir::new().unwrap(),
        }
    }

    fn marker(&self) -> PathBuf {
        self.temp.path().join("marker.done")
    }

    fn transcripts(&self) -> PathBuf {
        self.temp.path().join("projects/slug")
    }

    fn create_transcripts(&self) -> PathBuf {
        let dir = self.transcripts();
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn tty(&self) -> PathBuf {
        let tty = self.temp.path().join("tty");
        File::create(&tty).unwrap();
        tty
    }

    fn pid_file(&self) -> PathBuf {
        self.temp.path().join("child.pid")
    }

    fn bound(&self, tty: Option<PathBuf>, probe_every: Duration) -> StepBound {
        StepBound::new(LIMIT, vec![self.transcripts()], tty, probe_every)
    }

    /// Run `script` under `sh -c` with `$0` the marker, `$1` the transcript
    /// directory and `$2` the pid file.
    fn run(&self, script: &str, bound: &StepBound) -> Result<ClaudeOutcome> {
        let args = vec![
            "-c".to_owned(),
            script.to_owned(),
            self.marker().to_string_lossy().into_owned(),
            self.transcripts().to_string_lossy().into_owned(),
            self.pid_file().to_string_lossy().into_owned(),
        ];
        run_foreground_with(
            Path::new("/bin/sh"),
            self.temp.path(),
            &args,
            &self.marker(),
            None,
            bound,
        )
    }

    fn recorded_pid(&self) -> i32 {
        std::fs::read_to_string(self.pid_file())
            .unwrap()
            .trim()
            .parse()
            .unwrap()
    }
}

const SILENT: &str = "echo $$ > \"$2\"; exec sleep 60";

fn assert_stalled(result: Result<ClaudeOutcome>) -> Duration {
    let err = result.expect_err("a silent session was not stopped");
    let stalled = err
        .downcast_ref::<StepStalled>()
        .unwrap_or_else(|| panic!("not a StepStalled error: {err:#}"));
    stalled.idle
}

fn assert_exited_zero(result: Result<ClaudeOutcome>) {
    match result.expect("the session was stopped") {
        ClaudeOutcome::Exited(status) => assert_eq!(status.code(), Some(0)),
        ClaudeOutcome::Completed => panic!("expected Exited, got Completed"),
    }
}

/// Stamp one of `tty`'s times with the current time every 100 ms, on a
/// background thread, until the guard drops.
struct Toucher {
    stop: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl Toucher {
    fn start(tty: PathBuf, touch: fn(FileTimes, SystemTime) -> FileTimes) -> Toucher {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let handle = thread::spawn(move || {
            let file = File::options().write(true).open(&tty).unwrap();
            while !flag.load(Ordering::Relaxed) {
                file.set_times(touch(FileTimes::new(), SystemTime::now()))
                    .unwrap();
                thread::sleep(Duration::from_millis(100));
            }
        });
        Toucher {
            stop,
            handle: Some(handle),
        }
    }
}

impl Drop for Toucher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

#[test]
fn a_silent_session_is_stopped_and_reaped() {
    let scratch = Scratch::new();
    let start = Instant::now();
    let idle = assert_stalled(scratch.run(SILENT, &scratch.bound(None, PROBE)));
    assert!(idle >= LIMIT, "reported idle {idle:?} is below the limit");
    assert!(start.elapsed() < Duration::from_secs(10));
    let pid = scratch.recorded_pid();
    assert!(
        kill(Pid::from_raw(pid), None).is_err(),
        "the stalled child {pid} is still running"
    );
    assert!(!scratch.marker().exists());
}

const GROWING: &str = "i=0; while [ $i -lt 15 ]; do echo x >> \"$1/s.jsonl\"; sleep 0.2; \
                       i=$((i + 1)); done; exit 0";

#[test]
fn transcript_growth_keeps_the_session_alive() {
    let scratch = Scratch::new();
    scratch.create_transcripts();
    assert_exited_zero(scratch.run(GROWING, &scratch.bound(None, PROBE)));
}

#[test]
fn growth_counts_when_probes_are_rarer_than_the_limit() {
    // A 5 s probe interval against a 1 s limit: expiry must read the signals
    // afresh, else a growing session is stopped on a stale reading.
    let scratch = Scratch::new();
    scratch.create_transcripts();
    let bound = scratch.bound(None, Duration::from_secs(5));
    assert_exited_zero(scratch.run(GROWING, &bound));
}

#[test]
fn a_marker_present_at_expiry_completes_the_step() {
    let scratch = Scratch::new();
    let script = "sleep 0.8; touch \"$0\"; exec sleep 30";
    let outcome = scratch.run(script, &scratch.bound(None, PROBE)).unwrap();
    assert!(matches!(outcome, ClaudeOutcome::Completed));
    assert!(!scratch.marker().exists());
}

#[test]
fn an_unobservable_terminal_session_is_never_stopped() {
    let scratch = Scratch::new();
    let bound = scratch.bound(Some(scratch.tty()), PROBE);
    let start = Instant::now();
    assert_exited_zero(scratch.run("sleep 3; exit 0", &bound));
    assert!(start.elapsed() >= Duration::from_millis(2900));
}

#[test]
fn a_terminal_session_without_a_tty_path_is_never_stopped() {
    let scratch = Scratch::new();
    let mut bound = scratch.bound(None, PROBE);
    bound.on_terminal = true;
    assert_exited_zero(scratch.run("sleep 3; exit 0", &bound));
}

#[test]
fn a_marker_touched_during_teardown_completes_the_step() {
    let scratch = Scratch::new();
    let script = "trap 'touch \"$0\"; exit 0' TERM; while :; do sleep 0.1; done";
    let outcome = scratch.run(script, &scratch.bound(None, PROBE)).unwrap();
    assert!(matches!(outcome, ClaudeOutcome::Completed));
    assert!(!scratch.marker().exists());
}

#[test]
fn a_silent_terminal_session_with_transcripts_is_stopped() {
    let scratch = Scratch::new();
    scratch.create_transcripts();
    let bound = scratch.bound(Some(scratch.tty()), PROBE);
    assert_stalled(scratch.run(SILENT, &bound));
}

#[test]
fn a_terminal_read_counts_as_progress() {
    let scratch = Scratch::new();
    scratch.create_transcripts();
    let tty = scratch.tty();
    let bound = scratch.bound(Some(tty.clone()), PROBE);
    let _toucher = Toucher::start(tty, FileTimes::set_accessed);
    assert_exited_zero(scratch.run("sleep 3; exit 0", &bound));
}

#[test]
fn a_terminal_write_does_not_count_as_progress() {
    let scratch = Scratch::new();
    scratch.create_transcripts();
    let tty = scratch.tty();
    let bound = scratch.bound(Some(tty.clone()), PROBE);
    let _toucher = Toucher::start(tty, FileTimes::set_modified);
    assert_stalled(scratch.run(SILENT, &bound));
}

#[test]
fn a_transcript_older_than_the_spawn_is_not_progress() {
    let scratch = Scratch::new();
    let dir = scratch.create_transcripts();
    let old = File::create(dir.join("old.jsonl")).unwrap();
    let hour_ago = SystemTime::now() - Duration::from_secs(3600);
    old.set_times(FileTimes::new().set_modified(hour_ago))
        .unwrap();
    let bound = scratch.bound(Some(scratch.tty()), PROBE);
    assert_stalled(scratch.run(SILENT, &bound));
}

#[test]
#[serial_test::serial]
fn an_isolated_session_sees_only_the_environment_it_is_given() {
    let scratch = Scratch::new();
    let seen = scratch.temp.path().join("env");
    let args = [
        "-c".to_owned(),
        "/usr/bin/env > \"$0\"".to_owned(),
        seen.to_string_lossy().into_owned(),
    ];
    let env = [(OsString::from("GIVEN"), OsString::from("yes"))];
    let (shell, cwd) = (Path::new("/bin/sh"), scratch.temp.path());
    let planted = std::env::var_os("GITHUB_TOKEN");
    std::env::set_var("GITHUB_TOKEN", "planted-canary");
    let isolated =
        crate::claude::run_foreground_isolated(shell, cwd, &args, &scratch.marker(), &env);
    let isolated_env = std::fs::read_to_string(&seen);
    let inheriting = crate::claude::run_foreground(shell, cwd, &args, &scratch.marker());
    match planted {
        Some(value) => std::env::set_var("GITHUB_TOKEN", value),
        None => std::env::remove_var("GITHUB_TOKEN"),
    }

    assert_exited_zero(isolated);
    let isolated_env = isolated_env.unwrap();
    assert!(!isolated_env.contains("GITHUB_TOKEN"), "{isolated_env}");
    assert!(isolated_env.contains("GIVEN=yes"), "{isolated_env}");
    let teams = format!("{AGENT_TEAMS_ENV}=1");
    assert!(isolated_env.contains(&teams), "{isolated_env}");
    assert_exited_zero(inheriting);
    let inherited = std::fs::read_to_string(&seen).unwrap();
    assert!(inherited.contains("GITHUB_TOKEN=planted-canary"));
}
