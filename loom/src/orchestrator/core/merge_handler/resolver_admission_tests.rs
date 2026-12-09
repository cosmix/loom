//! Real CLI and daemon admission paths sharing a controlled backend.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::time::Duration;

use super::super::resolver_attempts::{merge_resolver_attempts, ReservedAttempt};
use super::test_fixtures::{orchestrator_with_conflict, repo_with_conflicting_stage_branches};
use crate::commands::stage::{test_spawn_merge_resolver, MergeResolverResult};
use crate::fs::stage_store::load_stage;
use crate::orchestrator::signals::{find_live_merge_session_for_stage, merge_test_backend};
use crate::test_stand_in::{require_signals, StandIn};

struct ChildGuard(Arc<Mutex<Option<StandIn>>>);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        // A test that panicked while holding the lock poisoned it; unwrapping
        // here would panic again during unwinding and abort the test binary.
        let mut slot = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        drop(slot.take());
    }
}

fn install_backend(
    work: &std::path::Path,
    fail_publication: bool,
) -> (
    mpsc::Sender<()>,
    mpsc::Receiver<String>,
    Arc<AtomicUsize>,
    ChildGuard,
) {
    let (entered, ready) = mpsc::channel();
    let (release, proceed) = mpsc::channel();
    let proceed = Mutex::new(proceed);
    let count = Arc::new(AtomicUsize::new(0));
    let child = Arc::new(Mutex::new(None::<StandIn>));
    let calls = count.clone();
    let child_slot = child.clone();
    let child_work = work.to_owned();
    merge_test_backend::install(
        work,
        Arc::new(move |mut session| {
            calls.fetch_add(1, Ordering::SeqCst);
            entered.send(session.id.clone()).unwrap();
            proceed.lock().unwrap().recv().unwrap();
            let process = StandIn::direct(std::process::Command::new("sleep").arg("60"));
            let pid = process.id();
            *child_slot.lock().unwrap() = Some(process);
            session.pid = Some(pid);
            let start = crate::process::process_start_time(pid).unwrap();
            std::fs::create_dir_all(child_work.join("pids"))?;
            std::fs::write(
                child_work
                    .join("pids")
                    .join(format!("{}-{}.pid", session.tracking_key, session.id)),
                format!("{pid}\n{start}\n"),
            )?;
            if fail_publication {
                session.stage_id = Some("wrong-stage".into());
            }
            Ok(session)
        }),
    );
    (release, ready, count, ChildGuard(child))
}

fn run_competition(
    repo: &std::path::Path,
    mut daemon: crate::orchestrator::core::Orchestrator,
    release: mpsc::Sender<()>,
    ready: mpsc::Receiver<String>,
    count: &AtomicUsize,
    fail_publication: bool,
) -> String {
    let work = daemon.config.work_dir.clone();
    let stage = load_stage("race", &work).unwrap();
    std::thread::scope(|scope| {
        let cli_stage = stage.clone();
        let cli_work = work.clone();
        let root = repo.to_owned();
        let cli = scope
            .spawn(move || test_spawn_merge_resolver(&cli_stage, &[], "main", &root, &cli_work));
        let id = ready.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(work.join("signals").join(format!("{id}.md")).exists());
        assert_eq!(merge_resolver_attempts(&work, "race"), 1);
        let attempt = ReservedAttempt::record(&work, "race", 1).unwrap();
        let daemon_stage = stage.clone();
        let (done, result) = mpsc::channel();
        let (starting, started) = mpsc::channel();
        scope.spawn(move || {
            starting.send(()).unwrap();
            done.send(daemon.spawn_merge_resolution_session(&daemon_stage, attempt))
                .unwrap()
        });
        started.recv().unwrap();
        assert!(result.recv_timeout(Duration::from_millis(100)).is_err());
        release.send(()).unwrap();
        let cli_result = cli.join().unwrap();
        assert_cli_result(cli_result, fail_publication, &work, &id);
        // The daemon waits for admission a bounded time: it either finds the
        // CLI's resolver or defers to its next tick. Neither starts a second one.
        match result.recv_timeout(Duration::from_secs(10)).unwrap() {
            Ok(spawned) => assert!(!spawned),
            Err(error) => assert_busy(&error),
        }
        assert_race_settled(&work, count, &id);
        id
    })
}

fn assert_race_settled(work: &std::path::Path, count: &AtomicUsize, id: &str) {
    assert_eq!(count.load(Ordering::SeqCst), 1);
    // The resolver runs even when its publication failed, so its attempt
    // stays counted and the next resolver escalates.
    assert_eq!(merge_resolver_attempts(work, "race"), 1);
    assert_eq!(
        find_live_merge_session_for_stage("race", work).unwrap(),
        Some(id.to_owned())
    );
    assert!(work.join("signals").join(format!("{id}.md")).exists());
}

fn assert_busy(error: &anyhow::Error) {
    let message = format!("{error:#}");
    assert!(
        message.contains("another process has held the lock"),
        "{message}"
    );
}

fn assert_cli_result(
    result: anyhow::Result<MergeResolverResult>,
    failure: bool,
    work: &std::path::Path,
    id: &str,
) {
    if failure {
        assert!(result.is_err());
        let saved = crate::fs::session_files::load_session_exact(work, id)
            .unwrap()
            .unwrap();
        assert_eq!(
            saved.status,
            crate::models::session::SessionStatus::Spawning
        );
    } else {
        assert!(matches!(result.unwrap(), MergeResolverResult::Spawned(ref found) if found == id));
    }
}

fn competing_launches(fail_publication: bool) {
    let repo = repo_with_conflicting_stage_branches(&["race"]);
    let daemon = orchestrator_with_conflict(repo.path(), "race");
    let work = daemon.config.work_dir.clone();
    let (release, ready, count, guard) = install_backend(&work, fail_publication);
    let id = run_competition(
        repo.path(),
        daemon,
        release,
        ready,
        &count,
        fail_publication,
    );
    merge_test_backend::remove(&work);
    drop(guard.0.lock().unwrap().take().unwrap());
    crate::fs::session_files::mark_session_terminal_reason(
        &work,
        &id,
        crate::models::session::SessionStatus::Crashed,
        crate::models::session::SessionExitReason::Crashed,
    )
    .unwrap();
    assert_eq!(
        find_live_merge_session_for_stage("race", &work).unwrap(),
        None
    );
}

/// A holder stopped with Ctrl-Z must not stall the daemon's tick. The deferral
/// spends no resolver attempt and leaves the stage waiting for its merge.
#[test]
fn a_held_admission_lock_defers_the_spawn_without_spending_an_attempt() {
    require_signals!();
    let repo = repo_with_conflicting_stage_branches(&["race"]);
    let mut daemon = orchestrator_with_conflict(repo.path(), "race");
    let work = daemon.config.work_dir.clone();
    let (release, _ready, count, _guard) = install_backend(&work, false);
    let before = load_stage("race", &work).unwrap().status;

    let holder = crate::fs::stage_admission::lock(&work, "race").unwrap();
    assert_eq!(daemon.spawn_merge_resolution_sessions().unwrap(), 0);
    assert_eq!(count.load(Ordering::SeqCst), 0);
    assert_eq!(merge_resolver_attempts(&work, "race"), 0);
    assert_eq!(load_stage("race", &work).unwrap().status, before);

    drop(holder);
    release.send(()).unwrap();
    assert_eq!(daemon.spawn_merge_resolution_sessions().unwrap(), 1);
    assert_eq!(count.load(Ordering::SeqCst), 1);
    assert_eq!(merge_resolver_attempts(&work, "race"), 1);
    merge_test_backend::remove(&work);
}

#[test]
fn cli_and_daemon_launch_only_one_resolver() {
    require_signals!();
    competing_launches(false);
}

#[test]
fn failed_publication_after_spawn_blocks_the_other_surface() {
    require_signals!();
    competing_launches(true);
}

fn retire_direct(work: &std::path::Path, result: MergeResolverResult) {
    let MergeResolverResult::Spawned(id) = result else {
        panic!("expected a direct resolver launch")
    };
    crate::fs::session_files::mark_session_terminal_reason(
        work,
        &id,
        crate::models::session::SessionStatus::Crashed,
        crate::models::session::SessionExitReason::Crashed,
    )
    .unwrap();
    crate::orchestrator::signals::remove_signal(&id, work).unwrap();
}

#[test]
fn direct_retries_keep_successful_attempts_and_refund_failed_spawns() {
    require_signals!();
    let repo = repo_with_conflicting_stage_branches(&["race"]);
    let daemon = orchestrator_with_conflict(repo.path(), "race");
    let work = &daemon.config.work_dir;
    let stage = load_stage("race", work).unwrap();
    let launch = || test_spawn_merge_resolver(&stage, &[], "main", repo.path(), work);
    merge_test_backend::install(work, Arc::new(Ok));
    for expected in [1, 2] {
        retire_direct(work, launch().unwrap());
        assert_eq!(merge_resolver_attempts(work, "race"), expected);
    }
    let at_spawn = work.clone();
    merge_test_backend::install(
        work,
        Arc::new(move |_| {
            assert_eq!(merge_resolver_attempts(&at_spawn, "race"), 3);
            anyhow::bail!("injected spawn failure")
        }),
    );
    assert!(launch().is_err());
    assert_eq!(merge_resolver_attempts(work, "race"), 2);
    merge_test_backend::remove(work);
}

#[test]
fn daemon_takeover_reserves_the_second_attempt_before_launch() {
    require_signals!();
    let repo = repo_with_conflicting_stage_branches(&["race"]);
    let mut daemon = orchestrator_with_conflict(repo.path(), "race");
    let work = daemon.config.work_dir.clone();
    let stage = load_stage("race", &work).unwrap();
    merge_test_backend::install(&work, Arc::new(Ok));
    retire_direct(
        &work,
        test_spawn_merge_resolver(&stage, &[], "main", repo.path(), &work).unwrap(),
    );
    assert_eq!(merge_resolver_attempts(&work, "race"), 1);
    let at_spawn = work.clone();
    merge_test_backend::install(
        &work,
        Arc::new(move |session| {
            assert_eq!(merge_resolver_attempts(&at_spawn, "race"), 2);
            Ok(session)
        }),
    );
    assert_eq!(daemon.spawn_merge_resolution_sessions().unwrap(), 1);
    assert_eq!(merge_resolver_attempts(&work, "race"), 2);
    merge_test_backend::remove(&work);
}
