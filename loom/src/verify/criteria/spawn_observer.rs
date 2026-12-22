//! Observer of the confined spawns one thread makes.
//!
//! The host child (`loom stage verify-host`) installs an observer that starts a
//! persistent group guardian before each confined command. Other processes
//! install no observer and retain the normal one-command process group.
//!
//! The observer belongs to the installing thread: a confined command another
//! thread spawns meanwhile is not the job's and must not join its guarded
//! groups or fail when the job's guardian start fails. A job that runs its
//! criteria on threads of its own hands the observer to each of them
//! ([`current_observer`], [`ObserverHandle::install`]; `slots::scoped` does
//! both). The threads then share one registry of live anchors, from which a
//! command learns whether it ran beside another ([`shared_session`]).

use std::cell::RefCell;
use std::marker::PhantomData;
use std::process::Child;
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use anyhow::Result;

use crate::process::{signal_group_id, wait_with_deadline};

/// Callback starts and records a guardian before the confined command spawns.
pub struct SpawnObserver(pub Box<dyn Fn() -> Result<GroupAnchor> + Send + Sync>);

/// A separate leader kept alive after the observed command exits. Its stop
/// callback addresses the leader through the host job's private control FIFO.
pub struct GroupAnchor {
    child: Child,
    stop: Box<dyn Fn() -> Result<()> + Send + Sync>,
    retired: bool,
    /// The observer that started this anchor, once it is registered there.
    observer: Weak<Installed>,
}

impl GroupAnchor {
    pub fn new(child: Child, stop: Box<dyn Fn() -> Result<()> + Send + Sync>) -> Self {
        Self {
            child,
            stop,
            retired: false,
            observer: Weak::new(),
        }
    }

    pub fn pgid(&self) -> u32 {
        self.child.id()
    }

    pub fn retire(&mut self) {
        if self.retired {
            return;
        }
        self.retired = true;
        // This direct child has not been reaped, so the kernel cannot recycle
        // its PID. Its numeric process group is safe to signal while held.
        let signalled = i32::try_from(self.pgid())
            .is_ok_and(|raw| signal_group_id(raw, nix::sys::signal::Signal::SIGKILL));
        if !signalled {
            let _ = (self.stop)();
        }
        // Before the reap below frees the pid for another anchor.
        if let Some(observer) = self.observer.upgrade() {
            observer.anchors().retain(|live| live.pgid != self.pgid());
        }
        if wait_with_deadline(&mut self.child, Duration::from_secs(1))
            .ok()
            .flatten()
            .is_some()
        {
            return;
        }
        tracing::warn!(pgid = self.pgid(), "criterion group anchor did not stop");
        // A still-owned, unreaped direct child cannot have a recycled PID.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for GroupAnchor {
    fn drop(&mut self) {
        self.retire();
    }
}

impl std::fmt::Debug for SpawnObserver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SpawnObserver").finish_non_exhaustive()
    }
}

/// An installed observer and the anchors it started that are not retired.
struct Installed {
    observer: SpawnObserver,
    anchors: Mutex<Vec<LiveAnchor>>,
}

struct LiveAnchor {
    pgid: u32,
    /// Another anchor was live at some time during this one's life. It stays
    /// set when the other retires: an orphan the other's command left still
    /// cannot be told from this one's.
    shared: bool,
}

impl Installed {
    fn anchors(&self) -> MutexGuard<'_, Vec<LiveAnchor>> {
        self.anchors.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn register(&self, pgid: u32) {
        let mut anchors = self.anchors();
        let shared = !anchors.is_empty();
        if shared {
            anchors.iter_mut().for_each(|live| live.shared = true);
        }
        anchors.push(LiveAnchor { pgid, shared });
    }
}

/// Clears the calling thread's observer when dropped. It cannot leave the
/// thread, so it clears the installing thread's slot; installs do not nest.
#[derive(Debug)]
#[must_use = "dropping the guard clears the spawn observer"]
pub struct SpawnObserverGuard {
    _not_send: PhantomData<Rc<()>>,
}

impl Drop for SpawnObserverGuard {
    fn drop(&mut self) {
        OBSERVER.with_borrow_mut(|slot| *slot = None);
    }
}

thread_local! {
    static OBSERVER: RefCell<Option<Arc<Installed>>> = const { RefCell::new(None) };
}

/// Install `observer` for every later confined spawn this thread makes,
/// replacing any current one. Dropping the returned guard clears it.
pub fn set_spawn_observer(observer: SpawnObserver) -> SpawnObserverGuard {
    let anchors = Mutex::default();
    ObserverHandle(Arc::new(Installed { observer, anchors })).install()
}

/// A thread's installed observer, to install on another thread of the job.
#[derive(Clone)]
pub(crate) struct ObserverHandle(Arc<Installed>);

impl ObserverHandle {
    /// Install the observer on the calling thread, as [`set_spawn_observer`]
    /// does.
    pub(crate) fn install(&self) -> SpawnObserverGuard {
        OBSERVER.with_borrow_mut(|slot| *slot = Some(Arc::clone(&self.0)));
        SpawnObserverGuard {
            _not_send: PhantomData,
        }
    }
}

/// The observer installed on the calling thread.
pub(crate) fn current_observer() -> Option<ObserverHandle> {
    OBSERVER.with_borrow(Option::clone).map(ObserverHandle)
}

/// Whether the command whose anchor leads group `anchor_pgid` has shared the
/// job child's session with another anchored command of this observer. False
/// for an anchor that is retired or that no observer of this thread started.
pub(super) fn shared_session(anchor_pgid: u32) -> bool {
    current_observer().is_some_and(|ObserverHandle(installed)| {
        let anchors = installed.anchors();
        anchors
            .iter()
            .any(|live| live.pgid == anchor_pgid && live.shared)
    })
}

/// Start an observed command's guardian, if this thread installed an observer.
pub(crate) fn prepare_group() -> Result<Option<GroupAnchor>> {
    // Cloned out first: the callback may spawn, and must not find the slot borrowed.
    let Some(ObserverHandle(installed)) = current_observer() else {
        return Ok(None);
    };
    let mut anchor = (installed.observer.0)()?;
    installed.register(anchor.pgid());
    anchor.observer = Arc::downgrade(&installed);
    Ok(Some(anchor))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failing_observer() -> SpawnObserver {
        SpawnObserver(Box::new(|| Err(anyhow::anyhow!("guardian refused"))))
    }

    #[test]
    fn another_threads_spawn_is_not_observed() {
        let _guard = set_spawn_observer(failing_observer());
        let elsewhere = std::thread::spawn(|| prepare_group().map(|anchor| anchor.is_none()));
        let unobserved = elsewhere.join().expect("the other thread panicked");
        assert!(
            unobserved.expect("another thread's spawn ran this thread's observer"),
            "another thread's spawn got this thread's anchor"
        );
        assert!(
            prepare_group().is_err(),
            "this thread's spawn was not observed"
        );
    }

    #[test]
    fn dropping_the_guard_clears_the_observer() {
        drop(set_spawn_observer(failing_observer()));
        assert!(prepare_group().expect("no observer").is_none());
    }

    /// An observer whose anchor is a process that waits in a group of its own.
    #[cfg(unix)]
    fn sleeping_observer() -> SpawnObserver {
        use std::os::unix::process::CommandExt;
        SpawnObserver(Box::new(|| {
            let anchor = std::process::Command::new("sleep")
                .arg("60")
                .process_group(0)
                .stdin(std::process::Stdio::null())
                .spawn()?;
            Ok(GroupAnchor::new(anchor, Box::new(|| Ok(()))))
        }))
    }

    #[cfg(unix)]
    #[test]
    fn anchors_of_one_observer_that_overlap_are_marked_shared() {
        crate::test_stand_in::require_signals!();
        let _guard = set_spawn_observer(sleeping_observer());
        let prepare = || prepare_group().expect("start an anchor").expect("observed");
        let first = prepare();
        assert!(!shared_session(first.pgid()), "an anchor alone is shared");

        let handle = current_observer().expect("installed on this thread");
        let second = std::thread::spawn(move || {
            let _guard = handle.install();
            let anchor = prepare_group().expect("start an anchor").expect("observed");
            (shared_session(anchor.pgid()), anchor)
        });
        let (second_shared, second) = second.join().expect("the other thread panicked");
        assert!(second_shared, "the later anchor is not marked");
        assert!(
            shared_session(first.pgid()),
            "the earlier anchor is not marked"
        );

        drop(second);
        assert!(shared_session(first.pgid()), "the mark was taken back");
        let retired = first.pgid();
        drop(first);
        assert!(!shared_session(retired), "a retired anchor is still listed");
        let third = prepare();
        assert!(
            !shared_session(third.pgid()),
            "an anchor started after the others retired is marked"
        );
    }
}
