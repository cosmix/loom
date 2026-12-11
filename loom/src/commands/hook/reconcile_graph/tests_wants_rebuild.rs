//! Rebuild, backoff, holder concurrency, and cancellation tests.
//!
//! Children are reaped; `SPAWN_ENABLED` stays false under `cfg(test)`.

use super::lock::{decide, read_lock, update_lock, LockDecision, LockState};
use super::tests::{degraded_pack, leave};
use super::*;
use crate::process::sandbox_probe::require_process_control;
use crate::test_stand_in::StandIn;
use serial_test::serial;
use std::os::unix::process::ExitStatusExt;
use std::sync::atomic::AtomicBool;
use tempfile::TempDir;

const DEBOUNCE_SECS: u64 = 600;
const STALE_LOCK_SECS: u64 = 1800;

pub(super) fn seed(lock_path: &Path, epoch: u64, pid: u32, failures: u32, pending: bool) {
    let state = LockState {
        epoch,
        pid,
        failures,
        pending,
        claim: 0,
    };
    update_lock(lock_path, |_| (Some(state), ())).expect("seed the lock");
}

/// A live child whose argv reads `sh -c "read line" hook reconcile-graph`.
///
/// `Command::spawn` returns once the kernel releases the parent inside the
/// child's `execve`, before the new image's argv is in place: until then
/// `/proc/<pid>/cmdline` reads empty (or the parent's argv), which the identity
/// check takes for an unrelated process. This waits for the argv, and panics
/// with the child's state when it never appears.
pub(super) fn fake_reconciler() -> StandIn {
    let mut child = StandIn::direct(
        Command::new("sh")
            .args(["-c", "read line", "hook", "reconcile-graph"])
            .stdin(Stdio::piped()),
    );
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let wanted = ["hook", "reconcile-graph"];
    loop {
        let argv = cancel::process_argv(child.id());
        if argv
            .as_ref()
            .is_some_and(|argv| wanted.iter().all(|word| argv.iter().any(|arg| arg == word)))
        {
            return child;
        }
        let exited = child.child().try_wait().expect("poll the stand-in");
        assert!(
            exited.is_none() && std::time::Instant::now() < deadline,
            "the stand-in never showed its argv: exited={exited:?}, last argv={argv:?}"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn lock_in(temp: &TempDir) -> PathBuf {
    temp.path().join("reconcile.lock")
}

/// A project root with a state directory, pinned through `LOOM_WORK_DIR`.
fn pinned_project(temp: &TempDir) -> ContextStore {
    let work = temp.path().join(".loom").join("work");
    std::fs::create_dir_all(&work).unwrap();
    std::env::remove_var("LOOM_STAGE_ID");
    std::env::set_var("LOOM_WORK_DIR", &work);
    let store = ContextStore::open(&WorkDir::new(temp.path()).unwrap()).unwrap();
    store.ensure().unwrap();
    store
}

fn built(stale: bool) -> Freshness {
    Freshness {
        revision: "abc".into(),
        stale,
        ..Freshness::default()
    }
}

#[test]
fn wants_rebuild_follows_the_state_table() {
    for degraded in [None, Some("degraded")] {
        assert!(wants_rebuild(&built(true), degraded));
        assert!(!wants_rebuild(&Freshness::never_built("x"), degraded));
        assert!(!wants_rebuild(&Freshness::unavailable("x"), degraded));
    }
    assert!(wants_rebuild(&built(false), Some("degraded")));
    assert!(!wants_rebuild(&built(false), None));
}

#[test]
#[serial]
fn never_built_degraded_pack_spawns_nothing() {
    let temp = TempDir::new().unwrap();
    let store = pinned_project(&temp);
    let before = SUPPRESSED_SPAWNS.load(Ordering::SeqCst);
    let never_built = ContextPack {
        semantic_freshness: Freshness::never_built("x"),
        ..degraded_pack()
    };

    spawn_if_needed(&never_built, temp.path());

    assert_eq!(SUPPRESSED_SPAWNS.load(Ordering::SeqCst), before);
    assert!(!reconcile_lock_path(&store, temp.path()).exists());

    // Control: the same environment does spawn for a built, degraded graph.
    spawn_if_needed(&degraded_pack(), temp.path());
    leave();
    assert_eq!(SUPPRESSED_SPAWNS.load(Ordering::SeqCst), before + 1);
}

#[test]
#[serial]
fn two_failed_runs_count_two_failures() {
    let temp = TempDir::new().unwrap();
    let store = pinned_project(&temp);
    let lock_path = reconcile_lock_path(&store, temp.path());
    let debounce = RetrievalConfig::load(temp.path()).reconcile_debounce_secs;
    let stale = RetrievalConfig::load(temp.path()).reconcile_stale_lock_secs;
    let config = RetrievalConfig::load(temp.path());

    try_spawn(temp.path(), unix_now()).unwrap();
    let claim = read_lock(&lock_path).unwrap().claim;
    run_passes(&lock_path, Some(claim), &config, || true);
    let first = read_lock(&lock_path).unwrap();
    assert_eq!((first.pid, first.failures), (0, 1), "{first:?}");
    let refused = decide(
        &lock_path,
        first.epoch + debounce * 2 - 1,
        debounce,
        stale,
        |_| true,
    );
    assert_eq!(refused, LockDecision::Skip);

    try_spawn(temp.path(), first.epoch + debounce * 2).unwrap();
    assert_eq!(read_lock(&lock_path).unwrap().pid, std::process::id());
    let claim = read_lock(&lock_path).unwrap().claim;
    run_passes(&lock_path, Some(claim), &config, || true);
    leave();

    let second = read_lock(&lock_path).unwrap();
    assert_eq!((second.pid, second.failures), (0, 2), "{second:?}");
    let window = debounce * 4;
    let before = decide(
        &lock_path,
        second.epoch + window - 1,
        debounce,
        stale,
        |_| true,
    );
    let after = decide(&lock_path, second.epoch + window, debounce, stale, |_| true);
    assert_eq!(before, LockDecision::Skip);
    assert_eq!(after, LockDecision::Spawn);
}

#[test]
fn pending_pass_keeps_the_lease_held() {
    let temp = TempDir::new().unwrap();
    let lock_path = lock_in(&temp);
    let me = std::process::id();
    let mut passes = 0;
    let config = RetrievalConfig::load(temp.path());

    run_passes(&lock_path, None, &config, || {
        passes += 1;
        if passes > 1 {
            let held = read_lock(&lock_path).unwrap();
            assert_eq!((held.pid, held.pending), (me, false), "pass {passes}");
        }
        if passes < 3 {
            // A request arrives while this pass runs: it queues, never spawns.
            let claim = try_claim(
                &lock_path,
                unix_now(),
                DEBOUNCE_SECS,
                STALE_LOCK_SECS,
                |_| true,
                7,
            );
            assert_eq!(claim, Claim::Queued, "pass {passes}");
        }
        false
    });

    assert_eq!(passes, 3, "each queued request earns exactly one more pass");
    let done = read_lock(&lock_path).unwrap();
    assert_eq!((done.pid, done.failures, done.pending), (0, 0, false));
}

#[test]
fn finish_after_takeover_keeps_the_new_holder() {
    let temp = TempDir::new().unwrap();
    let lock_path = lock_in(&temp);
    let config = RetrievalConfig::load(temp.path());

    run_passes(&lock_path, None, &config, || {
        seed(&lock_path, 200, 4242, 3, true);
        true
    });

    assert_eq!(
        std::fs::read_to_string(&lock_path).unwrap(),
        "200 4242 3 1\n"
    );
}

#[test]
fn pending_is_never_lost_across_threads() {
    const HOLDER: u32 = 4242;
    let temp = TempDir::new().unwrap();
    let lock_path = lock_in(&temp);
    let now = unix_now();

    for round in 0..100 {
        seed(&lock_path, now, HOLDER, 0, false);
        let stop = AtomicBool::new(false);
        std::thread::scope(|scope| {
            let reader = scope.spawn(|| {
                while !stop.load(Ordering::SeqCst) {
                    assert!(
                        read_lock(&lock_path).is_some(),
                        "round {round}: empty or partial lock"
                    );
                }
            });
            let claimer = scope.spawn(|| {
                try_claim(
                    &lock_path,
                    now + 1,
                    DEBOUNCE_SECS,
                    STALE_LOCK_SECS,
                    |_| true,
                    7,
                )
            });
            let finisher = scope.spawn(|| end_pass(&lock_path, now + 2, HOLDER, 0, false));
            let (claim, end) = (claimer.join().unwrap(), finisher.join().unwrap());
            stop.store(true, Ordering::SeqCst);
            reader.join().unwrap();

            match (claim, end) {
                // The request landed first: the holder saw it and keeps the lease.
                (Claim::Queued, PassEnd::Again) => {
                    let held = read_lock(&lock_path).unwrap();
                    assert_eq!((held.pid, held.pending), (HOLDER, false), "round {round}");
                }
                // The holder finished first: the request met a throttled marker.
                (Claim::Refused, PassEnd::Done) => {
                    assert_eq!(read_lock(&lock_path).unwrap().pid, 0, "round {round}");
                }
                other => panic!("round {round}: a queued request was lost: {other:?}"),
            }
        });
    }
}

#[test]
fn cancel_skips_a_decoy_process() {
    require_process_control!("cancel_skips_a_decoy_process");
    let temp = TempDir::new().unwrap();
    let lock_path = lock_in(&temp);
    let mut decoy = StandIn::direct(Command::new("sleep").arg("30"));
    seed(&lock_path, unix_now(), decoy.id(), 2, true);

    cancel::cancel_holder(&lock_path, unix_now());

    assert!(
        decoy.child().try_wait().unwrap().is_none(),
        "the decoy must survive"
    );
    let released = read_lock(&lock_path).unwrap();
    assert_eq!(
        (released.pid, released.failures, released.pending),
        (0, 2, false)
    );
}

#[test]
fn cancel_signals_a_holder_that_is_the_reconciler() {
    require_process_control!("cancel_signals_a_holder_that_is_the_reconciler");
    let temp = TempDir::new().unwrap();
    let lock_path = lock_in(&temp);
    let mut holder = fake_reconciler();
    seed(&lock_path, unix_now(), holder.id(), 1, false);

    cancel::cancel_holder(&lock_path, unix_now());

    assert_eq!(
        holder
            .wait_within(std::time::Duration::from_secs(10))
            .signal(),
        Some(libc::SIGTERM)
    );
    let released = read_lock(&lock_path).unwrap();
    assert_eq!((released.pid, released.failures), (0, 1));
}

#[test]
fn cancel_leaves_a_process_that_started_after_the_lease() {
    require_process_control!("cancel_leaves_a_process_that_started_after_the_lease");
    let temp = TempDir::new().unwrap();
    let lock_path = lock_in(&temp);
    let mut newcomer = fake_reconciler();
    // A lease stamped an hour ago cannot belong to a process that just started.
    seed(&lock_path, unix_now() - 3600, newcomer.id(), 0, false);

    cancel::cancel_holder(&lock_path, unix_now());

    assert!(
        newcomer.child().try_wait().unwrap().is_none(),
        "a reused pid must survive"
    );
    assert_eq!(read_lock(&lock_path).unwrap().pid, 0);
}

#[test]
fn failed_spawn_releases_the_lease_with_a_failure_and_backoff() {
    let temp = TempDir::new().unwrap();
    let lock_path = lock_in(&temp);
    let me = std::process::id();
    let now = 5_000;
    seed(&lock_path, now, me, 1, true);

    let result = spawn_claimed(&lock_path, now, me, |_| {
        Err(anyhow::anyhow!("spawn refused"))
    });

    assert!(result.is_err(), "the spawn error is still returned");
    let released = read_lock(&lock_path).unwrap();
    let expected = LockState {
        epoch: now,
        pid: 0,
        failures: 2,
        pending: true,
        claim: 0,
    };
    assert_eq!(released, expected);
    let window = DEBOUNCE_SECS * 4;
    let throttled = decide(
        &lock_path,
        now + window - 1,
        DEBOUNCE_SECS,
        STALE_LOCK_SECS,
        |_| true,
    );
    let elapsed = decide(
        &lock_path,
        now + window,
        DEBOUNCE_SECS,
        STALE_LOCK_SECS,
        |_| true,
    );
    assert_eq!(throttled, LockDecision::Skip);
    assert_eq!(elapsed, LockDecision::Spawn);
}

#[test]
fn failed_spawn_leaves_a_taken_over_lease_alone() {
    let temp = TempDir::new().unwrap();
    let lock_path = lock_in(&temp);
    seed(&lock_path, 200, 4242, 3, false);

    let result = spawn_claimed(&lock_path, 300, std::process::id(), |_| {
        Err(anyhow::anyhow!("spawn refused"))
    });

    assert!(result.is_err());
    assert_eq!(
        std::fs::read_to_string(&lock_path).unwrap(),
        "200 4242 3 0\n"
    );
}

#[test]
fn successful_spawn_keeps_the_lease_claimed() {
    let temp = TempDir::new().unwrap();
    let lock_path = lock_in(&temp);
    let me = std::process::id();
    seed(&lock_path, 300, me, 0, false);

    spawn_claimed(&lock_path, 300, me, |_| Ok(None)).unwrap();

    assert_eq!(read_lock(&lock_path).unwrap().pid, me);
}

#[path = "tests_wants_rebuild_cancel.rs"]
mod cancel_tests;
