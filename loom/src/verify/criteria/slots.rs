//! Check slots: how many project commands the host jobs of one project run at
//! once, counted across processes.
//!
//! A slot is an `flock` on `<state root>/check-slots/slot-<i>`. The kernel
//! drops it when its holder dies, so a crashed job leaves none held; the files
//! stay. Whoever takes a slot decides under the `gate` file's lock, and a
//! holder only ever releases, so the count is exact. A taker of every slot
//! keeps the gate for as long as it holds them: no single taker can decide
//! meanwhile, so it waits only for commands that already run.
//!
//! Nothing deadlocks: a taker of one slot never needs the gate while it holds
//! the slot, a thread never holds two [`Held`] at once, and a taker of every
//! slot locks them in ascending order.
//!
//! The pool belongs to the thread that entered it ([`enter_job_pool`]) and the
//! threads [`scoped`] starts from it. A host job, one process, enters it once;
//! a thread without one (the daemon, a check outside a job) takes no slot.

use std::cell::{Cell, RefCell};
use std::fs::File;
use std::marker::PhantomData;
use std::os::fd::{AsRawFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use nix::errno::Errno;

use super::spawn_observer::current_observer;
use crate::fs::{safe_fs, safe_read};
use crate::models::stage::StageType;

pub(crate) const SLOTS_DIR: &str = "check-slots";
/// The configuration key's own maximum, so the pool enforces what is shown.
pub(crate) const MAX_SLOTS: usize = crate::user_config::ceilings::MAX_CHECK_COMMANDS as usize;

const GATE: &str = "gate";
const SLOT_PREFIX: &str = "slot-";
/// Pause between two attempts of a command that waits for one slot.
const POLL: Duration = Duration::from_millis(100);

/// How many slots a job's commands hold each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SlotMode {
    One,
    All,
}

impl SlotMode {
    /// `All` for `StageType::IntegrationVerify`, `One` for every other type.
    pub(crate) fn for_stage(stage_type: StageType) -> Self {
        match stage_type {
            StageType::IntegrationVerify => Self::All,
            StageType::Standard | StageType::Knowledge | StageType::KnowledgeDistill => Self::One,
        }
    }
}

/// What a job's commands have waited for slots so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WaitState {
    /// Time at least one command of the job waited, finished waits only.
    pub(crate) waited: Duration,
    /// Set while a command of the job waits now.
    pub(crate) waiting_since: Option<DateTime<Utc>>,
}

pub(crate) type Ceiling = Arc<dyn Fn() -> usize + Send + Sync>;
pub(crate) type WaitSink = Arc<dyn Fn(WaitState) + Send + Sync>;

/// Whether taking a lock gives up when another holder has it.
#[derive(Clone, Copy)]
#[repr(i32)]
enum Take {
    Try = libc::LOCK_EX | libc::LOCK_NB,
    Wait = libc::LOCK_EX,
}

/// One held `flock`. Dropping it unlocks before the descriptor closes: a
/// command another thread is spawning holds a copy of the descriptor between
/// its fork and its exec, and a close alone would leave the lock with it.
struct Lock(OwnedFd);

impl Lock {
    fn take(file: OwnedFd, take: Take) -> nix::Result<Option<Self>> {
        loop {
            // SAFETY: `file` is an open descriptor this function owns.
            if unsafe { libc::flock(file.as_raw_fd(), take as i32) } == 0 {
                return Ok(Some(Self(file)));
            }
            match Errno::last() {
                Errno::EINTR => {}
                Errno::EWOULDBLOCK => return Ok(None),
                errno => return Err(errno),
            }
        }
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        // SAFETY: the descriptor is open until this value's field drops.
        unsafe { libc::flock(self.0.as_raw_fd(), libc::LOCK_UN) };
    }
}

/// The slot or slots of one command, released on drop.
#[must_use = "dropping it releases the slot"]
pub(crate) struct Held {
    /// Dropped before the gate, so whoever passes the gate next finds them free.
    _slots: Vec<Lock>,
    _gate: Option<Lock>,
}

/// The check slots of one state root.
pub(crate) struct Pool {
    root: OwnedFd,
    ceiling: Ceiling,
}

impl Pool {
    /// Creates `<state_root>/check-slots` (mode 0700) without following a link.
    pub(crate) fn new(state_root: &Path, ceiling: Ceiling) -> Result<Self> {
        let root = safe_fs::safe_open_dirfd(state_root)?;
        safe_fs::safe_create_dir_all_in_workdir(root.as_raw_fd(), Path::new(SLOTS_DIR), 0o700)
            .context("cannot create the check slots' directory")?;
        Ok(Self { root, ceiling })
    }

    /// One attempt, never sleeps; `None` when the gate is held or no slot is free.
    pub(crate) fn try_one(&self) -> Result<Option<Held>> {
        self.attempt_one(Take::Try)
    }

    /// Wait for one slot.
    pub(crate) fn one(&self) -> Result<Held> {
        loop {
            if let Some(held) = self.attempt_one(Take::Wait)? {
                return Ok(held);
            }
            std::thread::sleep(POLL);
        }
    }

    /// Wait for every slot.
    pub(crate) fn all(&self) -> Result<Held> {
        self.attempt_all(Take::Wait)?
            .context("a check slot's blocking lock was refused")
    }

    /// Take one slot if fewer commands hold one than the ceiling allows,
    /// taking the gate as `gate` says. Holders of an index at or above a
    /// lowered ceiling count until they release it.
    fn attempt_one(&self, gate: Take) -> Result<Option<Held>> {
        let Some(_gate) = self.lock(GATE, gate)? else {
            return Ok(None);
        };
        let ceiling = self.ceiling();
        let mut busy = 0;
        let mut free = None;
        for index in self.indices(ceiling)? {
            match self.lock(&slot_name(index), Take::Try)? {
                None => busy += 1,
                Some(slot) if index < ceiling && free.is_none() => free = Some(slot),
                Some(_released) => {}
            }
        }
        Ok(free.filter(|_| busy < ceiling).map(|slot| Held {
            _slots: vec![slot],
            _gate: None,
        }))
    }

    /// Take the gate, then every slot in ascending order.
    fn attempt_all(&self, take: Take) -> Result<Option<Held>> {
        let Some(gate) = self.lock(GATE, take)? else {
            return Ok(None);
        };
        let mut slots = Vec::new();
        for index in self.indices(self.ceiling())? {
            let Some(slot) = self.lock(&slot_name(index), take)? else {
                return Ok(None);
            };
            slots.push(slot);
        }
        Ok(Some(Held {
            _slots: slots,
            _gate: Some(gate),
        }))
    }

    /// The ceiling as configured now. Read at every attempt, so a change
    /// applies to the next command.
    fn ceiling(&self) -> usize {
        (self.ceiling)().clamp(1, MAX_SLOTS)
    }

    /// Every index below `ceiling`, and every index at or above it that has a
    /// file: a command may still hold one from before the ceiling was lowered.
    fn indices(&self, ceiling: usize) -> Result<Vec<usize>> {
        let entries = safe_read::list_dir_no_follow(&self.root, Path::new(SLOTS_DIR))
            .context("cannot list the check slots")?;
        let mut above: Vec<usize> = entries
            .iter()
            .filter_map(|(name, _)| slot_index(name.to_str()?))
            .filter(|index| *index >= ceiling)
            .collect();
        above.sort_unstable();
        Ok((0..ceiling).chain(above).collect())
    }

    /// Lock the file `name`, created on first use. Each call opens its own
    /// descriptor, so threads of one process contend as processes do.
    fn lock(&self, name: &str, take: Take) -> Result<Option<Lock>> {
        let path = PathBuf::from(SLOTS_DIR).join(name);
        let context = || format!("cannot lock the check slot file {}", path.display());
        // `O_NONBLOCK` keeps a planted FIFO from blocking the open.
        let flags = libc::O_RDWR | libc::O_CREAT | libc::O_NONBLOCK;
        let fd = safe_fs::open_safely(self.root.as_raw_fd(), &path, flags, 0o600)
            .with_context(context)?;
        let file = File::from(fd);
        safe_read::single_link_regular_file(&file).with_context(context)?;
        Lock::take(OwnedFd::from(file), take).with_context(context)
    }
}

fn slot_name(index: usize) -> String {
    format!("{SLOT_PREFIX}{index}")
}

/// The index `name` stands for, when it is exactly a slot file's name.
fn slot_index(name: &str) -> Option<usize> {
    let index = name.strip_prefix(SLOT_PREFIX)?.parse().ok()?;
    (slot_name(index) == name).then_some(index)
}

/// What a host job runs its commands under.
pub(crate) struct JobPool {
    pub(crate) pool: Pool,
    pub(crate) mode: SlotMode,
    /// Called when the job starts to wait and when it stops, in that order,
    /// and never for a command that found its slot free.
    pub(crate) on_wait: WaitSink,
}

/// The union of the job's wait intervals.
#[derive(Default)]
struct WaitClock {
    waiting: usize,
    /// The monotonic instant measures the wait; the date is what is reported.
    since: Option<(Instant, DateTime<Utc>)>,
    waited: Duration,
}

impl WaitClock {
    fn state(&self) -> WaitState {
        WaitState {
            waited: self.waited,
            waiting_since: self.since.map(|(_, date)| date),
        }
    }
}

struct EnteredJob {
    job: JobPool,
    clock: Mutex<WaitClock>,
}

impl EnteredJob {
    fn clock(&self) -> MutexGuard<'_, WaitClock> {
        self.clock.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Count the calling command as waiting until the result drops. The sink
    /// runs under the clock's lock, so it sees the states in order.
    fn start_waiting(&self) -> Waiting<'_> {
        let mut clock = self.clock();
        clock.waiting += 1;
        if clock.waiting == 1 {
            clock.since = Some((Instant::now(), Utc::now()));
            (self.job.on_wait)(clock.state());
        }
        Waiting(self)
    }
}

struct Waiting<'a>(&'a EnteredJob);

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        let mut clock = self.0.clock();
        clock.waiting -= 1;
        if clock.waiting == 0 {
            let since = clock.since.take();
            clock.waited += since.map_or(Duration::ZERO, |(began, _)| began.elapsed());
            (self.0.job.on_wait)(clock.state());
        }
    }
}

thread_local! {
    static JOB: RefCell<Option<Arc<EnteredJob>>> = const { RefCell::new(None) };
    static EXCLUSIVE: Cell<bool> = const { Cell::new(false) };
}

fn current_job() -> Option<Arc<EnteredJob>> {
    JOB.with_borrow(Option::clone)
}

/// Takes the calling thread out of its job's pool when dropped. It cannot
/// leave the thread; pools do not nest.
#[must_use = "dropping the guard leaves the job's pool"]
pub(crate) struct JobPoolGuard {
    _not_send: PhantomData<Rc<()>>,
}

impl Drop for JobPoolGuard {
    fn drop(&mut self) {
        JOB.with_borrow_mut(|job| *job = None);
    }
}

/// Install `job` for this thread and every thread [`scoped`] starts from it.
pub(crate) fn enter_job_pool(job: JobPool) -> JobPoolGuard {
    install(Arc::new(EnteredJob {
        job,
        clock: Mutex::default(),
    }))
}

fn install(job: Arc<EnteredJob>) -> JobPoolGuard {
    JOB.with_borrow_mut(|slot| *slot = Some(job));
    JobPoolGuard {
        _not_send: PhantomData,
    }
}

pub(crate) fn in_job() -> bool {
    JOB.with_borrow(Option::is_some)
}

/// The ceiling as read now, when this thread is in a job.
pub(crate) fn ceiling_now() -> Option<usize> {
    current_job().map(|entered| entered.job.pool.ceiling())
}

/// Run `f` with every command this thread runs holding every slot.
pub(crate) fn exclusive<T>(f: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            EXCLUSIVE.set(self.0);
        }
    }
    let _restore = Restore(EXCLUSIVE.replace(true));
    f()
}

/// The slot(s) for one command, waited for: `None` outside a job, every slot in
/// mode `All` or inside [`exclusive`], else one.
pub(crate) fn hold_for_command() -> Result<Option<Held>> {
    let Some(entered) = current_job() else {
        return Ok(None);
    };
    let pool = &entered.job.pool;
    let every = entered.job.mode == SlotMode::All || EXCLUSIVE.get();
    let at_once = if every {
        pool.attempt_all(Take::Try)?
    } else {
        pool.try_one()?
    };
    if at_once.is_some() {
        return Ok(at_once);
    }
    let _waiting = entered.start_waiting();
    if every { pool.all() } else { pool.one() }.map(Some)
}

/// `scope.spawn(f)` with this thread's job pool and spawn observer installed
/// in the new thread for the length of `f`.
pub(crate) fn scoped<'scope, 'env, T: Send + 'scope>(
    scope: &'scope std::thread::Scope<'scope, 'env>,
    f: impl FnOnce() -> T + Send + 'scope,
) -> std::thread::ScopedJoinHandle<'scope, T> {
    let job = current_job();
    let observer = current_observer();
    scope.spawn(move || {
        let _pool = job.map(install);
        let _observer = observer.map(|observer| observer.install());
        f()
    })
}

#[cfg(test)]
#[path = "slots_tests.rs"]
mod tests;
