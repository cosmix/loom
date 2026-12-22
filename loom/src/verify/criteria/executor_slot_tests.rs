use super::*;

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::process::{
    process_start_time, verify_process_identity, IdentityStatus, ProcessIdentity,
};
use crate::test_stand_in::{require_orphan_signals, Orphan, StandIn};
use crate::verify::criteria::escapees::lead_own_session;
use crate::verify::criteria::slots::{enter_job_pool, scoped, JobPool, Pool, SlotMode};
use crate::verify::criteria::{set_spawn_observer, GroupAnchor, SpawnObserver};

/// Longest any condition of these tests may take to hold.
const LIMIT: Duration = Duration::from_secs(20);
/// The directory in which a copy of the test binary runs its commands.
const COPY_ENV: &str = "LOOM_EXECUTOR_SLOT_TEST_COPY";

fn run(script: &str, dir: &Path, timeout: Duration) -> CriterionResult {
    let spec = CommandSpec::shell(script);
    run_spec_with_timeout(&spec, Some(dir), timeout, CommandConfinement::Inherit).unwrap()
}

fn wait_until(what: &str, mut holds: impl FnMut() -> bool) {
    let start = Instant::now();
    while !holds() {
        assert!(start.elapsed() < LIMIT, "{what} within {LIMIT:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_slot_wait_is_outside_the_timeout_and_the_duration() {
    const TIMEOUT: Duration = Duration::from_secs(1);
    const HELD_FOR: Duration = Duration::from_millis(1500);
    let root = tempfile::tempdir().unwrap();
    let pool = || Pool::new(root.path(), Arc::new(|| 1)).unwrap();
    let every = pool().all().unwrap();
    let waits = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&waits);
    let _job = enter_job_pool(JobPool {
        pool: pool(),
        mode: SlotMode::One,
        on_wait: Arc::new(move |_| seen.store(true, Ordering::SeqCst)),
    });
    let start = Instant::now();
    let result = std::thread::scope(|scope| {
        scope.spawn(|| {
            wait_until("the command waits", || waits.load(Ordering::SeqCst));
            std::thread::sleep(HELD_FOR);
            drop(every);
        });
        run("true", root.path(), TIMEOUT)
    });
    assert!(start.elapsed() >= HELD_FOR, "the command did not wait");
    assert!(result.success && !result.timed_out, "{result:?}");
    assert!(result.duration < TIMEOUT, "{result:?}");
}

#[test]
fn a_command_inherits_no_slot_descriptor() {
    let root = tempfile::tempdir().unwrap();
    let list = || run("ls /dev/fd", root.path(), LIMIT);
    let without = list();
    let _job = enter_job_pool(JobPool {
        pool: Pool::new(root.path(), Arc::new(|| 4)).unwrap(),
        mode: SlotMode::All,
        on_wait: Arc::new(|_| {}),
    });
    let with = list();
    assert!(without.success && with.success, "{without:?} {with:?}");
    assert_eq!(with.stdout, without.stdout);
}

/// The process whose pid the file at `path` holds, once it is written whole.
fn written_process(path: &Path) -> Option<ProcessIdentity> {
    let text = std::fs::read_to_string(path).ok()?;
    let pid = text.strip_suffix('\n')?.parse().ok()?;
    Some(ProcessIdentity {
        pid,
        start_time: Some(process_start_time(pid)?),
    })
}

/// Run by a copy of the test binary that leads its own session, as a host
/// job's child does: one command times out while another, which left an orphan
/// in the shared session, still runs.
fn run_two_commands(dir: &Path) {
    let _observer = set_spawn_observer(SpawnObserver(Box::new(|| {
        use std::os::unix::process::CommandExt;
        let anchor = Command::new("sleep")
            .arg("60")
            .process_group(0)
            .stdin(Stdio::null())
            .spawn()?;
        Ok(GroupAnchor::new(anchor, Box::new(|| Ok(()))))
    })));
    std::thread::scope(|scope| {
        let timed = scoped(scope, || {
            run("echo > up; sleep 30", dir, Duration::from_secs(2))
        });
        wait_until("the first command runs", || dir.join("up").exists());
        let sibling = scoped(scope, || {
            let script = "(sleep 30 > /dev/null 2>&1 & echo $! > orphan.pid); \
                          while [ ! -e go ]; do sleep 0.05; done";
            run(script, dir, LIMIT)
        });
        let mut orphan = None;
        wait_until("the second command leaves its orphan", || {
            orphan = written_process(&dir.join("orphan.pid"));
            orphan.is_some()
        });
        let orphan = orphan.unwrap();
        let _owned = Orphan::from_identity(orphan);
        assert!(!timed.is_finished(), "the commands did not overlap");
        assert!(timed.join().unwrap().timed_out);
        // A killed orphan stays in the table until init reaps it.
        std::thread::sleep(Duration::from_millis(300));
        let status = verify_process_identity(orphan);
        std::fs::write(dir.join("go"), "").unwrap();
        let sibling = sibling.join().unwrap();
        assert_eq!(
            status,
            IdentityStatus::VerifiedAlive,
            "the timeout killed the other command's process"
        );
        assert!(sibling.success, "{sibling:?}");
    });
}

#[test]
fn a_timeout_never_signals_a_sibling_command() {
    if let Some(dir) = std::env::var_os(COPY_ENV) {
        return run_two_commands(&PathBuf::from(dir));
    }
    require_orphan_signals!();
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("copy.log");
    let output = std::fs::File::create(&log).unwrap();
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([
            "--exact",
            "verify::criteria::executor::slot_tests::a_timeout_never_signals_a_sibling_command",
        ])
        .env(COPY_ENV, dir.path())
        .stdin(Stdio::null())
        .stdout(output.try_clone().unwrap())
        .stderr(output);
    lead_own_session(&mut command);
    let status = StandIn::direct(&mut command).wait_within(3 * LIMIT);
    let output = std::fs::read_to_string(&log).unwrap_or_default();
    assert!(status.success(), "the copy failed: {output}");
}
