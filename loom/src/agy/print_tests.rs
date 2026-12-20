//! The owner thread's rules, through a fake confined process: no test here
//! starts agy or a boundary.

use std::ffi::OsString;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::owner::{start_owned, Confined, ConfinedIo, Start};
use super::run::{start_boundary, MakePlan};
use super::stop::Phase;
use super::{
    collect_outcome, spawn_print, AgyRunEnd, PrintEnd, PrintRequest, PrintStatus, PrintStop,
    AGY_NOT_SIGNED_IN,
};
use crate::agy::home::{RunHome, TOKEN_FILE};
use crate::native_worker::boundary::Quiescence;
use crate::native_worker::ids::mint_invocation_id;
use crate::process::sandbox_probe::require_directory_owners;
use crate::test_private_dirs::{create_dirs, private_tempdir};

const RESULT_LINE: &str =
    "{\"event\":\"result\",\"result\":{\"status\":\"SUCCESS\",\"response\":\"OK\"}}\n";

/// A stdout that blocks until the test sends a chunk or drops the sender.
struct ChannelReader {
    chunks: Receiver<Vec<u8>>,
    pending: Vec<u8>,
}

impl Read for ChannelReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.pending.is_empty() {
            match self.chunks.recv() {
                Ok(chunk) => self.pending = chunk,
                Err(_) => return Ok(0),
            }
        }
        let served = buf.len().min(self.pending.len());
        buf[..served].copy_from_slice(&self.pending[..served]);
        self.pending.drain(..served);
        Ok(served)
    }
}

/// Records what the owner writes and whether it dropped the pipe.
struct Sink {
    written: Arc<Mutex<Vec<u8>>>,
    closed: Arc<AtomicBool>,
}

impl Write for Sink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.written.lock().expect("lock").extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Drop for Sink {
    fn drop(&mut self) {
        self.closed.store(true, Ordering::SeqCst);
    }
}

/// The test's side of a [`Fake`].
#[derive(Clone, Default)]
struct Probe {
    retires: Arc<Mutex<Vec<bool>>>,
    feed: Arc<Mutex<Option<Sender<Vec<u8>>>>>,
    written: Arc<Mutex<Vec<u8>>>,
    closed: Arc<AtomicBool>,
}

impl Probe {
    fn retires(&self) -> Vec<bool> {
        self.retires.lock().expect("lock").clone()
    }

    fn send(&self, text: &str) {
        let feed = self.feed.lock().expect("lock");
        feed.as_ref()
            .expect("the pipe is open")
            .send(text.as_bytes().to_vec())
            .expect("the reader is alive");
    }

    /// Closes the fake's stdout, as the process's exit does.
    fn close(&self) {
        drop(self.feed.lock().expect("lock").take());
    }
}

struct Fake {
    probe: Probe,
    reader: Option<ChannelReader>,
    verdict: Quiescence,
    run: Option<RunHome>,
}

fn fake(verdict: Quiescence, run: Option<RunHome>) -> (Fake, Probe) {
    let (sender, chunks) = channel();
    let probe = Probe::default();
    *probe.feed.lock().expect("lock") = Some(sender);
    let reader = ChannelReader {
        chunks,
        pending: Vec::new(),
    };
    let fake = Fake {
        probe: probe.clone(),
        reader: Some(reader),
        verdict,
        run,
    };
    (fake, probe)
}

impl Confined for Fake {
    fn take_io(&mut self) -> ConfinedIo {
        ConfinedIo {
            stdin: Some(Box::new(Sink {
                written: self.probe.written.clone(),
                closed: self.probe.closed.clone(),
            })),
            stdout: Box::new(self.reader.take().expect("io is taken once")),
            stderr: Box::new(std::io::empty()),
        }
    }

    fn exited(&mut self) -> bool {
        false
    }

    /// A kill closes the pipes, so the reader ends.
    fn retire(&mut self, kill_first: bool) -> Quiescence {
        self.probe.retires.lock().expect("lock").push(kill_first);
        self.probe.close();
        if let Some(run) = self.run.take() {
            run.finish(&self.verdict).expect("the run home settles");
        }
        self.verdict.clone()
    }
}

fn stalled() -> (Fake, Probe) {
    fake(Quiescence::Released, None)
}

fn launch(fake: Fake, timeout: Duration, stop: PrintStop) -> (JoinHandle<PrintEnd>, PrintStop) {
    let start: Start = Box::new(move |_| Ok(Some(Box::new(fake) as Box<dyn Confined>)));
    start_owned(start, Box::new(collect_outcome), Vec::new(), timeout, stop).expect("a run")
}

const LONG: Duration = Duration::from_secs(60);

#[test]
fn deadline_ends_a_stalled_run_without_a_waiter() {
    let (fake, probe) = stalled();
    let (owner, _) = launch(fake, Duration::from_millis(200), PrintStop::new());
    std::thread::sleep(Duration::from_secs(1));
    assert!(owner.is_finished(), "the owner ended the run by itself");
    assert_eq!(probe.retires(), vec![true], "one retire, kill first");
    match owner.join().expect("no panic") {
        AgyRunEnd::TimedOut { after } => assert_eq!(after, Duration::from_millis(200)),
        other => panic!("expected a timeout, got {other:?}"),
    }
}

#[test]
fn stop_before_spawn_starts_nothing() {
    let stop = PrintStop::new();
    stop.stop();
    let started = Arc::new(AtomicBool::new(false));
    let seen = started.clone();
    let start: Start = Box::new(move |_| {
        seen.store(true, Ordering::SeqCst);
        Ok(None)
    });
    let (owner, _) = start_owned(start, Box::new(collect_outcome), Vec::new(), LONG, stop)
        .expect("a stopped run still reports");
    assert!(matches!(
        owner.join().expect("no panic"),
        AgyRunEnd::Stopped
    ));
    assert!(!started.load(Ordering::SeqCst), "the start never ran");
}

#[test]
fn stop_during_spawn_is_seen() {
    let (fake, probe) = stalled();
    let start: Start = Box::new(move |stop| {
        stop.stop();
        Ok(Some(Box::new(fake) as Box<dyn Confined>))
    });
    let (owner, _) = start_owned(
        start,
        Box::new(collect_outcome),
        Vec::new(),
        LONG,
        PrintStop::new(),
    )
    .expect("a run");
    assert!(matches!(
        owner.join().expect("no panic"),
        AgyRunEnd::Stopped
    ));
    assert_eq!(probe.retires(), vec![true]);
}

#[test]
fn stop_during_run_retires_and_reports_stopped() {
    let (fake, probe) = stalled();
    let (owner, stop) = launch(fake, LONG, PrintStop::new());
    assert!(stop.stop_and_wait(Duration::from_secs(5)), "teardown done");
    assert_eq!(probe.retires(), vec![true], "retired before the wait ended");
    assert!(matches!(
        owner.join().expect("no panic"),
        AgyRunEnd::Stopped
    ));
}

#[test]
fn stop_after_completion_is_a_noop() {
    let (fake, probe) = stalled();
    let (owner, stop) = launch(fake, LONG, PrintStop::new());
    probe.send(RESULT_LINE);
    probe.close();
    match owner.join().expect("no panic") {
        AgyRunEnd::Exited(Ok(outcome)) => assert_eq!(outcome.status, PrintStatus::Success),
        other => panic!("expected a result, got {other:?}"),
    }
    stop.stop();
    assert!(stop.stop_and_wait(Duration::from_secs(1)));
    assert_eq!(probe.retires(), vec![false], "one retire, no kill first");
}

#[test]
fn start_error_reaches_the_caller() {
    let stop = PrintStop::new();
    let start: Start = Box::new(|_| Err(anyhow::anyhow!("boom")));
    let error = start_owned(
        start,
        Box::new(collect_outcome),
        Vec::new(),
        LONG,
        stop.clone(),
    )
    .expect_err("the start error");
    assert!(format!("{error:#}").contains("boom"), "{error:#}");
    assert_eq!(stop.phase(), Phase::Done);
}

#[test]
fn shared_flag_stops_a_run() {
    let flag = Arc::new(AtomicBool::new(false));
    let (fake, probe) = stalled();
    let (owner, stop) = launch(fake, LONG, PrintStop::from_flag(flag.clone()));
    let begun = Instant::now();
    flag.store(true, Ordering::SeqCst);
    assert!(matches!(
        owner.join().expect("no panic"),
        AgyRunEnd::Stopped
    ));
    assert!(begun.elapsed() < Duration::from_secs(2), "stopped promptly");
    assert_eq!(probe.retires(), vec![true]);
    assert!(stop.stop_and_wait(Duration::from_secs(1)));
}

#[test]
fn deadline_leaves_a_shared_flag_unset() {
    let flag = Arc::new(AtomicBool::new(false));
    let (fake, _probe) = stalled();
    let (owner, _) = launch(
        fake,
        Duration::from_millis(200),
        PrintStop::from_flag(flag.clone()),
    );
    assert!(matches!(
        owner.join().expect("no panic"),
        AgyRunEnd::TimedOut { .. }
    ));
    assert!(
        !flag.load(Ordering::SeqCst),
        "the daemon's flag is untouched"
    );
}

#[test]
fn a_normal_exit_leaves_a_shared_flag_unset() {
    let flag = Arc::new(AtomicBool::new(false));
    let (fake, probe) = stalled();
    let (owner, _) = launch(fake, LONG, PrintStop::from_flag(flag.clone()));
    probe.send(RESULT_LINE);
    probe.close();
    assert!(matches!(
        owner.join().expect("no panic"),
        AgyRunEnd::Exited(Ok(_))
    ));
    assert!(!flag.load(Ordering::SeqCst));
}

/// A signed-in login home `<root>/agy/home` and the run home created over it.
fn run_home_in(root: &Path) -> RunHome {
    let login = root.join("agy/home");
    let tokens = login.join(".gemini/antigravity-cli");
    create_dirs(&tokens).expect("a token directory");
    std::fs::write(tokens.join(TOKEN_FILE), "token").expect("a token");
    let id = mint_invocation_id().expect("an invocation id");
    RunHome::create(&login, &id, None).expect("a run home")
}

/// Whether the run directory and the lease exist after a stop.
fn stop_a_run_over(verdict: Quiescence) -> (bool, bool) {
    let dir = private_tempdir();
    let root = dir.path().canonicalize().expect("a canonical root");
    let run = run_home_in(&root);
    let (run_dir, lease) = (
        run.root().to_path_buf(),
        root.join("agy/leases").join(run.run_id()),
    );
    let (fake, _probe) = fake(verdict, Some(run));
    let (owner, stop) = launch(fake, LONG, PrintStop::new());
    assert!(stop.stop_and_wait(Duration::from_secs(5)));
    assert!(matches!(
        owner.join().expect("no panic"),
        AgyRunEnd::Stopped
    ));
    (run_dir.exists(), lease.exists())
}

#[test]
fn stop_with_an_unverified_boundary_keeps_the_run_directory_and_lease() {
    require_directory_owners!("stop_with_an_unverified_boundary_keeps_the_run_directory_and_lease");
    let (run_dir, lease) = stop_a_run_over(Quiescence::Unverified("members remain".into()));
    assert!(run_dir, "the run directory stays");
    assert!(lease, "the lease stays");
}

#[test]
fn stop_with_a_released_boundary_removes_the_run_directory_and_lease() {
    require_directory_owners!("stop_with_a_released_boundary_removes_the_run_directory_and_lease");
    let (run_dir, lease) = stop_a_run_over(Quiescence::Released);
    assert!(!run_dir, "the run directory is gone");
    assert!(!lease, "the lease is gone");
}

#[test]
fn a_stop_set_before_the_start_creates_no_run_directory() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let root = dir.path().canonicalize().expect("a canonical root");
    let login = root.join("agy/home");
    let stop = PrintStop::new();
    stop.stop();
    let make: MakePlan = Box::new(|_| panic!("nothing is prepared after a stop"));
    let start: Start = Box::new(move |stop| start_boundary(stop, &login, make));
    let (owner, _) = start_owned(start, Box::new(collect_outcome), Vec::new(), LONG, stop)
        .expect("a stopped run reports");
    assert!(matches!(
        owner.join().expect("no panic"),
        AgyRunEnd::Stopped
    ));
    assert!(!root.join("agy").exists(), "no agy directory was created");
}

#[test]
fn a_reused_stop_handle_is_refused() {
    let stop = PrintStop::new();
    let start: Start = Box::new(|_| Ok(None));
    let (owner, _) = start_owned(
        start,
        Box::new(collect_outcome),
        Vec::new(),
        LONG,
        stop.clone(),
    )
    .expect("the first run");
    owner.join().expect("no panic");
    let start: Start = Box::new(|_| Ok(None));
    let error = start_owned(start, Box::new(collect_outcome), Vec::new(), LONG, stop)
        .expect_err("the second run is refused");
    assert!(
        format!("{error:#}").contains("already served a run"),
        "{error:#}"
    );
}

#[test]
fn the_input_is_written_and_stdin_closed() {
    let (fake, probe) = stalled();
    let start: Start = Box::new(move |_| Ok(Some(Box::new(fake) as Box<dyn Confined>)));
    let (owner, _) = start_owned(
        start,
        Box::new(collect_outcome),
        b"prompt line\n".to_vec(),
        LONG,
        PrintStop::new(),
    )
    .expect("a run");
    probe.send(RESULT_LINE);
    probe.close();
    owner.join().expect("no panic");
    let waited = Instant::now();
    while !probe.closed.load(Ordering::SeqCst) && waited.elapsed() < Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(probe.closed.load(Ordering::SeqCst), "stdin was dropped");
    assert_eq!(*probe.written.lock().expect("lock"), b"prompt line\n");
}

#[test]
fn a_collector_error_carries_the_stderr_tail() {
    struct Noisy(Fake);
    impl Confined for Noisy {
        fn take_io(&mut self) -> ConfinedIo {
            let mut io = self.0.take_io();
            io.stderr = Box::new(std::io::Cursor::new(b"login expired\n".to_vec()));
            io
        }
        fn exited(&mut self) -> bool {
            false
        }
        fn retire(&mut self, kill_first: bool) -> Quiescence {
            self.0.retire(kill_first)
        }
    }
    let (fake, probe) = stalled();
    let start: Start = Box::new(move |_| Ok(Some(Box::new(Noisy(fake)) as Box<dyn Confined>)));
    let (owner, _) = start_owned(
        start,
        Box::new(collect_outcome),
        Vec::new(),
        LONG,
        PrintStop::new(),
    )
    .expect("a run");
    probe.send("{\"event\":\"init\"}\n");
    probe.close();
    let AgyRunEnd::Exited(Err(error)) = owner.join().expect("no panic") else {
        panic!("expected a parse error");
    };
    let text = format!("{error:#}");
    assert!(text.contains("no result event"), "{text}");
    assert!(text.contains("login expired"), "{text}");
}

#[test]
fn into_result_texts_name_the_end() {
    let timed: PrintEnd = AgyRunEnd::TimedOut {
        after: Duration::from_secs(1500),
    };
    assert_eq!(
        format!("{:#}", timed.into_result().expect_err("a timeout")),
        "agy did not finish within 1500 s"
    );
    let stopped: PrintEnd = AgyRunEnd::Stopped;
    assert_eq!(
        format!("{:#}", stopped.into_result().expect_err("a stop")),
        "agy run stopped"
    );
}

fn request(model: &str, effort: &str) -> PrintRequest {
    PrintRequest {
        prompt: "hello".to_string(),
        model: model.to_string(),
        effort: effort.to_string(),
        cwd: PathBuf::from("/nonexistent"),
        writable: false,
        extra_env: Vec::new(),
        timeout: LONG,
    }
}

#[test]
fn an_unknown_model_or_effort_is_refused_before_anything_starts() {
    let stop = PrintStop::new();
    for (model, effort) in [("gemini-9", "high"), ("gemini-4-carbon", "xhigh")] {
        let error = spawn_print(&request(model, effort), &stop)
            .err()
            .expect("an unknown model id is refused");
        assert!(
            format!("{error:#}").contains("unknown agy model"),
            "{error:#}"
        );
    }
    assert_eq!(
        stop.phase(),
        Phase::Idle,
        "a refusal leaves the handle fresh"
    );
}

/// Pins the named variables; restores them on drop.
struct EnvGuard(Vec<(&'static str, Option<OsString>)>);

impl EnvGuard {
    fn pin(vars: &[(&'static str, &Path)]) -> Self {
        let saved = vars
            .iter()
            .map(|(name, _)| (*name, std::env::var_os(name)))
            .collect();
        for (name, value) in vars {
            std::env::set_var(name, value);
        }
        Self(saved)
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        for (name, value) in &self.0 {
            match value {
                Some(value) => std::env::set_var(name, value),
                None => std::env::remove_var(name),
            }
        }
    }
}

#[test]
#[serial_test::serial]
fn a_login_home_that_is_not_signed_in_is_refused() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let root = dir.path().canonicalize().expect("a canonical root");
    let bin = root.join("bin");
    std::fs::create_dir_all(&bin).expect("a bin directory");
    // Found on PATH and never run: the login check comes first.
    let agy = bin.join("agy");
    std::fs::write(&agy, "#!/bin/sh\nexit 1\n").expect("a stub");
    std::fs::set_permissions(&agy, std::fs::Permissions::from_mode(0o755)).expect("executable");
    let _env = EnvGuard::pin(&[("HOME", &root), ("LOOM_HOME", &root), ("PATH", &bin)]);
    let stop = PrintStop::new();
    let error = spawn_print(&request("gemini-helium", "high"), &stop)
        .err()
        .expect("no login, no run");
    assert_eq!(format!("{error:#}"), AGY_NOT_SIGNED_IN);
    assert_eq!(stop.phase(), Phase::Idle);
}
