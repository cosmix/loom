//! Frozen contracts of the check slots: the ceiling counts holders across
//! every pool opened on one state root and is read at each attempt, and a
//! taker of every slot is not starved by takers of one.
//!
//! Two `Pool` values on one state root stand for two host jobs: each opens its
//! own descriptors, so they contend as two processes do.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tempfile::TempDir;

use super::slots::{Held, Pool};

/// Longest any step of these tests may take.
const LIMIT: Duration = Duration::from_secs(20);
/// How long single takers must be refused without a break before the taker of
/// every slot counts as holding them out: far longer than one attempt.
const REFUSED_FOR: Duration = Duration::from_secs(1);
const STEP: Duration = Duration::from_millis(5);

/// A pool on `root` whose ceiling is `ceiling`'s value at each read.
fn pool(root: &Path, ceiling: &Arc<AtomicUsize>) -> Pool {
    let ceiling = Arc::clone(ceiling);
    Pool::new(root, Arc::new(move || ceiling.load(Ordering::SeqCst))).expect("open the pool")
}

fn try_one(pool: &Pool) -> Option<Held> {
    pool.try_one().expect("try for one slot")
}

/// Contract `never-more-commands-than-the-ceiling-and-a-lowered-ceiling-applies-next`.
#[test]
fn never_more_commands_than_the_ceiling_and_a_lowered_ceiling_applies_next() {
    let root = TempDir::new().expect("state root");
    let ceiling = Arc::new(AtomicUsize::new(2));
    let one_job = pool(root.path(), &ceiling);
    let other_job = pool(root.path(), &ceiling);

    let index_zero = try_one(&one_job).expect("the first of two slots is free");
    let index_one = try_one(&other_job).expect("the second of two slots is free");
    assert!(try_one(&one_job).is_none(), "a third holder at ceiling 2");
    assert!(try_one(&other_job).is_none(), "a third holder at ceiling 2");

    ceiling.store(1, Ordering::SeqCst);
    drop(index_zero);
    for job in [&one_job, &other_job] {
        assert!(
            try_one(job).is_none(),
            "the holder above the lowered ceiling still runs"
        );
    }
    drop(index_one);
    let first = try_one(&one_job).expect("every earlier holder has ended");
    assert!(
        try_one(&other_job).is_none(),
        "a second holder at ceiling 1"
    );

    ceiling.store(3, Ordering::SeqCst);
    let second = try_one(&other_job).expect("a second holder at ceiling 3");
    let third = try_one(&one_job).expect("a third holder at ceiling 3");
    assert!(try_one(&one_job).is_none(), "a fourth holder at ceiling 3");
    assert!(
        try_one(&other_job).is_none(),
        "a fourth holder at ceiling 3"
    );
    drop((first, second, third));
}

/// Wait until every attempt of `REFUSED_FOR` in a row is refused. An attempt
/// that succeeds gives its slot back at once and starts the count again.
fn wait_until_single_takers_are_refused(pool: &Pool) {
    let start = Instant::now();
    let mut refused_since = None;
    loop {
        if try_one(pool).is_some() {
            refused_since = None;
        } else if refused_since.get_or_insert_with(Instant::now).elapsed() >= REFUSED_FOR {
            return;
        }
        assert!(
            start.elapsed() < LIMIT,
            "single takers kept taking the free slot past the waiting taker of every slot"
        );
        std::thread::sleep(STEP);
    }
}

/// Contract `an-all-slot-taker-is-not-starved-by-single-takers`.
#[test]
fn an_all_slot_taker_is_not_starved_by_single_takers() {
    let root = TempDir::new().expect("state root");
    let ceiling = Arc::new(AtomicUsize::new(2));
    let [running, every, newcomer] = [(); 3].map(|()| pool(root.path(), &ceiling));

    std::thread::scope(|scope| {
        // Locals of this closure: a failed assertion drops them, which lets
        // the thread below finish instead of hanging the scope.
        let one = try_one(&running).expect("a free pool gives one slot");
        let (took, taken) = channel();
        let (release, released) = channel::<()>();
        let every = &every;
        let taker = scope.spawn(move || {
            let held = every.all().expect("take every slot");
            let _ = took.send(());
            let _ = released.recv();
            drop(held);
        });

        wait_until_single_takers_are_refused(&newcomer);
        assert_eq!(
            taken.try_recv(),
            Err(TryRecvError::Empty),
            "every slot was taken while a command still held one"
        );

        drop(one);
        taken
            .recv_timeout(LIMIT)
            .expect("the taker of every slot returns once the running command ends");
        assert!(
            try_one(&newcomer).is_none(),
            "a single taker got a slot while another command holds every one"
        );

        drop(release);
        taker.join().expect("the taker of every slot");
        assert!(
            try_one(&newcomer).is_some(),
            "the slots are free once the taker of every slot has ended"
        );
    });
}
