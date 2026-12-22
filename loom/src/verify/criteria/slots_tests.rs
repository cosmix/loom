use super::*;

use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use tempfile::TempDir;

use crate::test_stand_in::{require_signals, StandIn};
use crate::verify::criteria::{set_spawn_observer, SpawnObserver};

/// Longest any condition of these tests may take to hold.
const LIMIT: Duration = Duration::from_secs(30);
const STEP: Duration = Duration::from_millis(10);
/// The state root on which a copy of the test binary takes slots.
const COPY_ROOT_ENV: &str = "LOOM_SLOTS_TEST_COPY";
/// How many slots the copy takes: `one` or `all`.
const COPY_MODE_ENV: &str = "LOOM_SLOTS_TEST_MODE";
const COPY_CEILING: usize = 4;

struct Slots {
    root: TempDir,
    ceiling: Arc<AtomicUsize>,
}

impl Slots {
    fn new(ceiling: usize) -> Self {
        Self {
            root: TempDir::new().unwrap(),
            ceiling: Arc::new(AtomicUsize::new(ceiling)),
        }
    }

    /// A new handle, which opens its own descriptors as another job does.
    fn pool(&self) -> Pool {
        let ceiling = Arc::clone(&self.ceiling);
        Pool::new(
            self.root.path(),
            Arc::new(move || ceiling.load(Ordering::SeqCst)),
        )
        .unwrap()
    }

    fn set_ceiling(&self, ceiling: usize) {
        self.ceiling.store(ceiling, Ordering::SeqCst);
    }
}

fn taken(pool: &Pool) -> Held {
    pool.try_one().unwrap().expect("a slot is free")
}

fn is_free(pool: &Pool) -> bool {
    pool.try_one().unwrap().is_some()
}

fn wait_until(what: &str, mut holds: impl FnMut() -> bool) {
    let start = Instant::now();
    while !holds() {
        assert!(start.elapsed() < LIMIT, "{what} within {LIMIT:?}");
        std::thread::sleep(STEP);
    }
}

#[test]
fn a_single_taker_takes_free_indices_up_to_the_ceiling() {
    let slots = Slots::new(2);
    let pool = slots.pool();
    let _held = [taken(&pool), taken(&pool)];
    assert!(!is_free(&pool));
}

#[test]
fn a_lowered_ceiling_waits_for_holders_above_it() {
    let slots = Slots::new(3);
    let pool = slots.pool();
    let [zero, one, two] = [(); 3].map(|()| taken(&pool));
    slots.set_ceiling(1);
    drop(zero);
    assert!(!is_free(&pool), "two holders above the ceiling still run");
    drop(one);
    assert!(!is_free(&pool), "a holder above the ceiling still runs");
    drop(two);
    assert!(is_free(&pool));
}

#[test]
fn a_raised_ceiling_applies_at_the_next_attempt() {
    let slots = Slots::new(1);
    let pool = slots.pool();
    let _held = taken(&pool);
    assert!(!is_free(&pool));
    slots.set_ceiling(2);
    assert!(is_free(&pool));
}

#[test]
fn an_all_taker_blocks_new_single_takers_and_waits_for_running_ones() {
    let slots = Slots::new(2);
    let [running, every, newcomer] = [(); 3].map(|()| slots.pool());
    std::thread::scope(|scope| {
        let one = taken(&running);
        let taker = scope.spawn(move || every.all().unwrap());
        // A slot stays free, so only the gate can refuse the newcomer.
        wait_until("the taker of every slot holds the gate", || {
            !is_free(&newcomer)
        });
        assert!(
            !taker.is_finished(),
            "every slot was taken beside a running command"
        );
        drop(one);
        let all = taker.join().unwrap();
        assert!(!is_free(&newcomer));
        drop(all);
        assert!(is_free(&newcomer));
    });
}

#[test]
fn two_all_takers_never_hold_at_once() {
    let slots = Slots::new(3);
    let intervals = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..2 {
            let pool = slots.pool();
            let intervals = &intervals;
            scope.spawn(move || {
                for _ in 0..5 {
                    let held = pool.all().unwrap();
                    let entered = Instant::now();
                    std::thread::sleep(STEP);
                    intervals.lock().unwrap().push((entered, Instant::now()));
                    drop(held);
                }
            });
        }
    });
    let mut intervals = intervals.into_inner().unwrap();
    intervals.sort();
    assert_eq!(intervals.len(), 10);
    for pair in intervals.windows(2) {
        assert!(pair[0].1 <= pair[1].0, "two takers held every slot at once");
    }
}

#[test]
fn a_dropped_held_frees_its_slot() {
    let slots = Slots::new(1);
    let pool = slots.pool();
    let held = taken(&pool);
    // A copy of the descriptor, as a command being spawned has one, does not
    // keep the slot.
    let copy = held._slots[0].0.try_clone().unwrap();
    assert!(!is_free(&pool));
    drop(held);
    assert!(is_free(&pool));
    drop(copy);
}

#[test]
fn a_planted_symlink_is_refused() {
    let slots = Slots::new(1);
    let pool = slots.pool();
    let outside = TempDir::new().unwrap();
    let target = outside.path().join("target");
    std::fs::write(&target, "untouched").unwrap();
    let missing = outside.path().join("missing");
    let slot = slots.root.path().join(SLOTS_DIR).join(slot_name(0));

    std::os::unix::fs::symlink(&target, &slot).unwrap();
    assert!(pool.try_one().is_err());
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "untouched");

    std::fs::remove_file(&slot).unwrap();
    std::os::unix::fs::symlink(&missing, &slot).unwrap();
    assert!(pool.try_one().is_err());
    assert!(!missing.exists(), "a file was created through the link");
}

#[test]
fn outside_a_job_no_slot_is_taken() {
    assert!(!in_job());
    assert_eq!(ceiling_now(), None);
    assert!(hold_for_command().unwrap().is_none());
}

/// A job pool on `slots` with the states its sink saw, in order.
fn job(slots: &Slots, mode: SlotMode) -> (JobPoolGuard, Arc<Mutex<Vec<WaitState>>>) {
    let states = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&states);
    let guard = enter_job_pool(JobPool {
        pool: slots.pool(),
        mode,
        on_wait: Arc::new(move |state| sink.lock().unwrap().push(state)),
    });
    (guard, states)
}

#[test]
fn the_wait_clock_counts_overlapping_waits_once() {
    const HELD_FOR: Duration = Duration::from_millis(600);
    let slots = Slots::new(2);
    let (_job, states) = job(&slots, SlotMode::One);
    let entered = current_job().unwrap();
    let every = slots.pool().all().unwrap();
    let start = Instant::now();
    std::thread::scope(|scope| {
        let waiters = [(); 2].map(|()| scoped(scope, || hold_for_command().unwrap().is_some()));
        wait_until("both commands wait", || entered.clock().waiting == 2);
        assert!(states.lock().unwrap()[0].waiting_since.is_some());
        std::thread::sleep(HELD_FOR);
        drop(every);
        for waiter in waiters {
            assert!(waiter.join().unwrap(), "a command in a job holds no slot");
        }
    });
    let elapsed = start.elapsed();
    let last = *states.lock().unwrap().last().unwrap();
    assert_eq!(last.waiting_since, None);
    assert!(last.waited >= HELD_FOR, "{last:?}");
    assert!(last.waited <= elapsed, "{last:?} in {elapsed:?}");
}

#[test]
fn a_free_slot_is_taken_without_a_wait() {
    let slots = Slots::new(2);
    let (_job, states) = job(&slots, SlotMode::One);
    let other = slots.pool();
    let one = hold_for_command().unwrap();
    assert!(is_free(&other), "a command took more than its one slot");
    drop(one);
    exclusive(|| {
        let _every = hold_for_command().unwrap();
        assert!(!is_free(&other), "an exclusive command left a slot free");
    });
    let _one = hold_for_command().unwrap();
    assert!(is_free(&other), "the exclusive mode outlived its command");
    assert!(states.lock().unwrap().is_empty(), "a wait was reported");
}

#[test]
fn scoped_threads_inherit_the_pool_and_the_observer() {
    let slots = Slots::new(7);
    let (_job, _states) = job(&slots, SlotMode::One);
    let _observer = set_spawn_observer(SpawnObserver(Box::new(|| {
        Err(anyhow::anyhow!("no command runs here"))
    })));
    let seen = || (in_job(), ceiling_now(), current_observer().is_some());
    std::thread::scope(|scope| {
        let inherited = scoped(scope, seen).join().unwrap();
        assert_eq!(inherited, (true, Some(7), true));
        let bare = scope.spawn(seen).join().unwrap();
        assert_eq!(bare, (false, None, false));
    });
}

/// Run by a copy of the test binary: hold the slots until the parent kills it.
fn hold_as_copy(root: &Path) {
    let pool = Pool::new(root, Arc::new(|| COPY_CEILING)).unwrap();
    let _held = match std::env::var(COPY_MODE_ENV).unwrap().as_str() {
        "one" => taken(&pool),
        _ => pool.all().unwrap(),
    };
    std::fs::write(root.join("held"), "").unwrap();
    std::thread::sleep(2 * LIMIT);
}

/// A copy of the test binary that holds `mode`'s slots of `root`.
fn holding_process(root: &Path, mode: &str) -> StandIn {
    let held = root.join("held");
    let _ = std::fs::remove_file(&held);
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([
            "--exact",
            "verify::criteria::slots::tests::a_slot_held_by_another_process_counts_and_is_freed_when_it_dies",
        ])
        .env(COPY_ROOT_ENV, root)
        .env(COPY_MODE_ENV, mode)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let copy = StandIn::direct(&mut command);
    wait_until("the copy holds its slots", || held.exists());
    copy
}

#[test]
fn a_slot_held_by_another_process_counts_and_is_freed_when_it_dies() {
    if let Some(root) = std::env::var_os(COPY_ROOT_ENV) {
        return hold_as_copy(Path::new(&root));
    }
    require_signals!();
    let slots = Slots::new(1);
    let pool = slots.pool();

    let copy = holding_process(slots.root.path(), "one");
    assert!(!is_free(&pool), "the other process's slot is not counted");
    drop(copy); // Kills and reaps it.
    wait_until("the dead process's slot is free", || is_free(&pool));

    slots.set_ceiling(COPY_CEILING);
    let copy = holding_process(slots.root.path(), "all");
    assert!(!is_free(&pool), "the other process holds every slot");
    slots.set_ceiling(2);
    assert!(!is_free(&pool), "the other process holds every slot");
    drop(copy);
    wait_until("the dead process's slots are free", || is_free(&pool));
    let _held = [taken(&pool), taken(&pool)];
    assert!(!is_free(&pool));
}
