//! Tests for the two-signal shutdown registry.

use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Barrier, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::shutdown::{Shutdown, ShutdownHook, ShutdownStep, SignalHandler};

const WAIT: Duration = Duration::from_secs(10);

type Log = Arc<Mutex<Vec<String>>>;

fn hook(name: &'static str, drain: impl FnOnce() + Send + 'static) -> ShutdownHook {
    ShutdownHook {
        name,
        drain: Box::new(drain),
        abort: Box::new(|| {}),
    }
}

fn recording(log: &Log) -> impl Fn(&str) + Send + Sync + 'static {
    let log = Arc::clone(log);
    move |line| log.lock().unwrap().push(line.to_owned())
}

fn lines(log: &Log) -> Vec<String> {
    log.lock().unwrap().clone()
}

/// Join `handle` on a helper thread so a hung drain fails the test instead
/// of hanging it.
fn joins_within(handle: JoinHandle<()>, limit: Duration) -> bool {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = handle.join();
        let _ = tx.send(());
    });
    rx.recv_timeout(limit).is_ok()
}

fn wait_until(what: &str, condition: impl Fn() -> bool) {
    let deadline = Instant::now() + WAIT;
    while !condition() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(10));
    }
}

fn gated(name: &'static str) -> (ShutdownHook, mpsc::Sender<()>) {
    let (tx, rx): (_, Receiver<()>) = mpsc::channel();
    let drain = move || {
        let _ = rx.recv();
    };
    (hook(name, drain), tx)
}

#[test]
fn drains_run_concurrently() {
    let shutdown = Shutdown::new();
    let barrier = Arc::new(Barrier::new(2));
    for name in ["first", "second"] {
        let barrier = Arc::clone(&barrier);
        shutdown.register(hook(name, move || {
            barrier.wait();
        }));
    }
    assert!(!shutdown.is_stopping());
    let handle = shutdown.begin(|_| {});
    assert!(shutdown.is_stopping());
    assert!(joins_within(handle, WAIT), "both drains must run at once");
}

#[test]
fn report_names_the_running_hooks() {
    let shutdown = Shutdown::new();
    let (a, release_a) = gated("a");
    let (b, release_b) = gated("b");
    shutdown.register(a);
    shutdown.register(b);
    let log = Log::default();
    let handle = shutdown.begin(recording(&log));
    assert_eq!(lines(&log), ["waiting on: a, b"]);
    release_a.send(()).unwrap();
    wait_until("a to finish", || lines(&log).len() == 2);
    assert_eq!(lines(&log)[1], "finished: a");
    release_b.send(()).unwrap();
    assert!(joins_within(handle, WAIT));
    assert_eq!(
        lines(&log),
        ["waiting on: a, b", "finished: a", "finished: b"]
    );
}

#[test]
fn abort_all_runs_each_pending_abort_once_in_order() {
    let shutdown = Shutdown::new();
    let log = Log::default();
    let drained = Arc::new(AtomicUsize::new(0));
    for name in ["x", "y"] {
        let (log, drained) = (Arc::clone(&log), Arc::clone(&drained));
        shutdown.register(ShutdownHook {
            name,
            drain: Box::new(move || {
                drained.fetch_add(1, Ordering::SeqCst);
            }),
            abort: Box::new(move || log.lock().unwrap().push(name.to_owned())),
        });
    }
    shutdown.abort_all();
    shutdown.abort_all();
    assert_eq!(lines(&log), ["x", "y"]);
    assert!(shutdown.is_stopping());
    assert!(joins_within(shutdown.begin(|_| {}), WAIT));
    assert_eq!(
        drained.load(Ordering::SeqCst),
        0,
        "aborted drains never start"
    );
}

#[test]
fn abort_all_skips_finished_drains_and_stops_running_ones() {
    let shutdown = Shutdown::new();
    let aborted = Log::default();
    let (stop, stopped) = mpsc::channel::<()>();
    let record = |name: &'static str| {
        let aborted = Arc::clone(&aborted);
        Box::new(move || aborted.lock().unwrap().push(name.to_owned()))
    };
    shutdown.register(ShutdownHook {
        name: "quick",
        drain: Box::new(|| {}),
        abort: record("quick"),
    });
    let abort_slow = record("slow");
    shutdown.register(ShutdownHook {
        name: "slow",
        drain: Box::new(move || {
            let _ = stopped.recv();
        }),
        abort: Box::new(move || {
            abort_slow();
            let _ = stop.send(());
        }),
    });
    let log = Log::default();
    let handle = shutdown.begin(recording(&log));
    wait_until("quick to finish", || {
        lines(&log).contains(&"finished: quick".to_owned())
    });
    shutdown.abort_all();
    shutdown.abort_all();
    assert!(
        joins_within(handle, WAIT),
        "the abort must end the slow drain"
    );
    assert_eq!(lines(&aborted), ["slow"]);
}

#[test]
fn a_late_registration_drains_at_once() {
    let shutdown = Shutdown::new();
    let log = Log::default();
    assert!(joins_within(shutdown.begin(recording(&log)), WAIT));
    let (tx, rx) = mpsc::channel();
    shutdown.register(hook("late", move || tx.send(()).unwrap()));
    rx.recv_timeout(WAIT).expect("late drain ran");
    wait_until("late to finish", || lines(&log).len() == 2);
    assert_eq!(lines(&log), ["waiting on: late", "finished: late"]);
}

static EXIT_CODE: AtomicUsize = AtomicUsize::new(0);

fn fake_exit(code: i32) -> ! {
    EXIT_CODE.store(code as usize, Ordering::SeqCst);
    panic!("exit {code}");
}

#[test]
fn second_signal_aborts_then_exits_130() {
    let shutdown = Arc::new(Shutdown::new());
    let aborts = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&aborts);
    shutdown.register(ShutdownHook {
        name: "server",
        drain: Box::new(|| {}),
        abort: Box::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        }),
    });
    let firsts = Arc::new(AtomicUsize::new(0));
    let first = Arc::clone(&firsts);
    let on_first = Box::new(move || {
        first.fetch_add(1, Ordering::SeqCst);
    });
    let handler = SignalHandler::new(Arc::clone(&shutdown), on_first, fake_exit);
    handler.on_signal();
    assert_eq!(firsts.load(Ordering::SeqCst), 1);
    assert_eq!(aborts.load(Ordering::SeqCst), 0);
    let second = panic::catch_unwind(AssertUnwindSafe(|| handler.on_signal()));
    assert!(second.is_err(), "the second signal exits");
    assert_eq!(EXIT_CODE.load(Ordering::SeqCst), 130);
    assert_eq!(aborts.load(Ordering::SeqCst), 1);
    assert_eq!(firsts.load(Ordering::SeqCst), 1);
}

fn joined_at(handle: JoinHandle<()>) -> Receiver<Instant> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        handle.join().unwrap();
        let _ = tx.send(Instant::now());
    });
    rx
}

fn blocking_hook(name: &'static str) -> (ShutdownHook, Receiver<()>, mpsc::Sender<()>) {
    let (started, running) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let hook = hook(name, move || {
        started.send(()).unwrap();
        let _ = wait.recv();
    });
    (hook, running, release)
}

#[test]
fn test_steps_run_in_order_and_join_after_finish_turns() {
    use ShutdownStep::*;
    let shutdown = Shutdown::new();
    let (tx, rx) = mpsc::channel();
    for step in [FinishTurns, WritePendingText, RefuseNew, Announce] {
        let tx = tx.clone();
        shutdown.register_step(
            step,
            hook("timed", move || {
                let start = Instant::now();
                if step == Announce {
                    thread::sleep(Duration::from_millis(50));
                }
                tx.send((step, start, Instant::now())).unwrap();
            }),
        );
    }
    let joined = joined_at(shutdown.begin(|_| {}));
    let mut previous_end = None;
    for step in [Announce, RefuseNew, WritePendingText, FinishTurns] {
        let (actual, start, end) = rx.recv_timeout(WAIT).unwrap();
        assert_eq!(actual, step);
        if let Some(previous_end) = previous_end {
            assert!(start >= previous_end);
        }
        previous_end = Some(end);
    }
    assert!(joined.recv_timeout(WAIT).unwrap() >= previous_end.unwrap());
}

#[test]
fn test_late_announce_starts_during_finish_and_delays_join() {
    let shutdown = Shutdown::new();
    let (finish, running, release_finish) = blocking_hook("finish");
    shutdown.register(finish);
    let log = Log::default();
    let joined = joined_at(shutdown.begin(recording(&log)));
    running.recv_timeout(WAIT).unwrap();
    let (late, running, release_late) = blocking_hook("late announce");
    shutdown.register_step(ShutdownStep::Announce, late);
    running.recv_timeout(WAIT).unwrap();
    release_finish.send(()).unwrap();
    wait_until("finish to end", || {
        lines(&log).contains(&"finished: finish".to_owned())
    });
    assert_eq!(
        joined.recv_timeout(Duration::from_millis(50)),
        Err(mpsc::RecvTimeoutError::Timeout)
    );
    release_late.send(()).unwrap();
    joined.recv_timeout(WAIT).unwrap();
}

#[test]
fn test_registration_during_announce_joins_its_named_step() {
    let shutdown = Shutdown::new();
    let (announce, running, release) = blocking_hook("announce");
    shutdown.register_step(ShutdownStep::Announce, announce);
    let handle = shutdown.begin(|_| {});
    running.recv_timeout(WAIT).unwrap();
    let (pending, pending_running, pending_release) = blocking_hook("pending text");
    shutdown.register_step(ShutdownStep::WritePendingText, pending);
    let (also_announce, also_running, also_release) = blocking_hook("second announce");
    shutdown.register_step(ShutdownStep::Announce, also_announce);
    also_running.recv_timeout(WAIT).unwrap();
    release.send(()).unwrap();
    assert_eq!(
        pending_running.recv_timeout(Duration::from_millis(50)),
        Err(mpsc::RecvTimeoutError::Timeout)
    );
    also_release.send(()).unwrap();
    pending_running.recv_timeout(WAIT).unwrap();
    pending_release.send(()).unwrap();
    assert!(joins_within(handle, WAIT));
}

#[test]
fn test_budget_abandons_a_blocked_hook_and_retains_its_abort() {
    let budget = Duration::from_millis(50);
    let shutdown = Shutdown::with_budgets([Some(budget), None, None, None]);
    let (mut blocked, running, release) = blocking_hook("blocked");
    let (aborted, abort_rx) = mpsc::channel();
    blocked.abort = Box::new(move || {
        aborted.send(()).unwrap();
        release.send(()).unwrap();
    });
    shutdown.register_step(ShutdownStep::Announce, blocked);
    let (next, next_rx) = mpsc::channel();
    shutdown.register_step(
        ShutdownStep::RefuseNew,
        hook("next", move || {
            next.send(Instant::now()).unwrap();
        }),
    );
    let log = Log::default();
    let start = Instant::now();
    let handle = shutdown.begin(recording(&log));
    running.recv_timeout(WAIT).unwrap();
    assert!(next_rx.recv_timeout(WAIT).unwrap() >= start + budget);
    assert!(joins_within(handle, WAIT));
    shutdown.abort_all();
    abort_rx.recv_timeout(WAIT).unwrap();
    wait_until("abandoned hook to exit", || {
        lines(&log).contains(&"finished: blocked".to_owned())
    });
    let abandoned: Vec<_> = lines(&log)
        .into_iter()
        .filter(|line| line.starts_with("abandoned: "))
        .collect();
    assert_eq!(abandoned, ["abandoned: blocked (Announce)"]);
}

#[test]
fn test_abort_removes_queued_drains_and_aborts_later_registrations() {
    let shutdown = Shutdown::new();
    let (mut announce, running, release) = blocking_hook("announce");
    announce.abort = Box::new(move || release.send(()).unwrap());
    shutdown.register_step(ShutdownStep::Announce, announce);
    let (drained, drains) = mpsc::channel();
    let (aborted, aborts) = mpsc::channel();
    let queued = |name| {
        let (drained, aborted) = (drained.clone(), aborted.clone());
        ShutdownHook {
            name,
            drain: Box::new(move || drained.send(name).unwrap()),
            abort: Box::new(move || aborted.send(name).unwrap()),
        }
    };
    shutdown.register_step(ShutdownStep::WritePendingText, queued("pending text"));
    shutdown.register(queued("finish"));
    let handle = shutdown.begin(|_| {});
    running.recv_timeout(WAIT).unwrap();
    shutdown.abort_all();
    shutdown.register(queued("late"));
    shutdown.abort_all();
    assert!(joins_within(handle, WAIT));
    assert_eq!(
        aborts.try_iter().collect::<Vec<_>>(),
        ["pending text", "finish", "late"]
    );
    assert!(drains.try_iter().next().is_none());
}

#[test]
fn panicking_abort_allows_later_abort_and_exit() {
    let shutdown = Arc::new(Shutdown::new());
    let (record, observed) = mpsc::channel();
    shutdown.register(ShutdownHook {
        abort: Box::new(|| panic!("failed abort")),
        ..hook("first", || {})
    });
    shutdown.register(ShutdownHook {
        abort: Box::new(move || record.send(()).unwrap()),
        ..hook("second", || {})
    });
    let handler = SignalHandler::new(shutdown, Box::new(|| {}), |code| panic::panic_any(code));
    handler.on_signal();
    let exit = panic::catch_unwind(AssertUnwindSafe(|| handler.on_signal())).unwrap_err();
    assert_eq!(exit.downcast_ref::<i32>(), Some(&130));
    observed.try_recv().unwrap();
}

/// A deadline counted from the late registration ends the join no earlier
/// than `registered + budget`; the original one ends it about `budget / 2`
/// sooner. The join is compared with that instant, never timed from the
/// release, so scheduler delay counts against the margin only once.
#[test]
fn late_blocked_hook_shares_original_deadline() {
    let budget = Duration::from_secs(1);
    let shutdown = Shutdown::with_budgets([Some(budget), None, None, None]);
    let (finish, running, release) = blocking_hook("finish");
    shutdown.register(finish);
    let joined = joined_at(shutdown.begin(|_| {}));
    running.recv_timeout(WAIT).unwrap();
    // Announce has already ended. Spend part of its original budget in FinishTurns.
    thread::sleep(budget / 2);
    let (late, started, _hold) = blocking_hook("late");
    let registered = Instant::now();
    shutdown.register_step(ShutdownStep::Announce, late);
    started.recv_timeout(WAIT).unwrap();
    release.send(()).unwrap();
    let joined = joined
        .recv_timeout(WAIT)
        .expect("the shutdown never joined");
    assert!(
        joined < registered + budget,
        "late hook extended its step deadline: joined {:?} after registering",
        joined - registered
    );
}
