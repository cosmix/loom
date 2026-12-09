//! The per-stage merge-resolver attempt counter: written by the daemon's spawn
//! loop, read by it, by `loom status`, and by `loom stage merge`.

use crate::fs::locking::{atomic_write_locked, locked_dir_update};
use anyhow::Context;
use std::path::{Path, PathBuf};

#[cfg(test)]
std::thread_local! {
    static REFUSED_RECORDING: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Exercise reservation failure after a readable counter, without relying on
/// filesystem permissions that privileged test runners can bypass.
#[cfg(test)]
pub(in crate::orchestrator::core) fn with_recording_failure<R>(
    work_dir: &Path,
    run: impl FnOnce() -> R,
) -> R {
    struct Restore(Option<PathBuf>);
    impl Drop for Restore {
        fn drop(&mut self) {
            REFUSED_RECORDING.with(|refused| refused.replace(self.0.take()));
        }
    }
    let _restore =
        Restore(REFUSED_RECORDING.with(|refused| refused.replace(Some(work_dir.into()))));
    run()
}

/// Maximum number of merge-resolver sessions the daemon will spawn for a single
/// stage before giving up and routing it to `NeedsHumanReview`. It counts every
/// resolver session, the first included.
///
/// Without this cap a resolver that fails fast and deterministically would be
/// respawned on every ~5s poll cycle (a proven-dead resolver's signal is
/// retired by discovery), each
/// spawn on the merge slot, opus at high from the second attempt.
pub(crate) const MAX_MERGE_RESOLVER_ATTEMPTS: u32 = 6;

/// Directory holding per-stage merge-resolver attempt counters.
///
/// Stored on disk (rather than in memory) so the cap survives daemon
/// restarts — a resolver that crash-loops across restarts must not reset
/// its budget each time `loom run` starts.
pub(in crate::orchestrator::core) fn attempts_dir(work_dir: &Path) -> PathBuf {
    work_dir.join("merge-resolver-attempts")
}

/// The counter file for `stage_id` under the `.loom/work` directory `work_dir`.
pub(in crate::orchestrator::core) fn attempts_file(work_dir: &Path, stage_id: &str) -> PathBuf {
    attempts_dir(work_dir).join(format!("{stage_id}.count"))
}

/// Resolver sessions spawned so far for `stage_id`; 0 when no counter exists.
/// A counter that exists but cannot be read or parsed, or a counter path that
/// is not a regular file, reads as `MAX_MERGE_RESOLVER_ATTEMPTS`: a count
/// nobody can read must never reopen the budget. Reads only, so status
/// collection may call it.
pub(crate) fn merge_resolver_attempts(work_dir: &Path, stage_id: &str) -> u32 {
    recorded_attempts(work_dir, stage_id).unwrap_or(MAX_MERGE_RESOLVER_ATTEMPTS)
}

/// Reserve the next direct launch under the stage admission and resolver locks.
pub(crate) fn reserve_merge_resolver_attempt(
    work_dir: &Path,
    stage_id: &str,
) -> anyhow::Result<ReservedAttempt> {
    let count = merge_resolver_attempts(work_dir, stage_id);
    check_budget(stage_id, count)?;
    ReservedAttempt::record(work_dir, stage_id, count)
        .with_context(|| format!("Failed to reserve merge resolver attempt for {stage_id}"))
}

fn check_budget(stage_id: &str, count: u32) -> anyhow::Result<()> {
    anyhow::ensure!(count < MAX_MERGE_RESOLVER_ATTEMPTS,
        "Resolver attempt limit reached for {stage_id}. In the stage worktree, run `git merge`, resolve conflicts and run `loom stage complete`.");
    Ok(())
}

/// An absent counter starts at zero; an unreadable counter exhausts the budget.
fn recorded_attempts(work_dir: &Path, stage_id: &str) -> Option<u32> {
    let root = work_dir.canonicalize().ok()?;
    let relative = Path::new("merge-resolver-attempts").join(format!("{stage_id}.count"));
    match crate::fs::safe_read::read_to_string_bounded(&root, &relative, 128) {
        Ok(count) => count.trim().parse().ok(),
        Err(error) if crate::fs::safe_read::is_not_found(&error) => Some(0),
        Err(_) => None,
    }
}

/// A merge-resolver attempt recorded before its session spawns, so no resolver
/// ever runs uncounted. Dropped without [`ReservedAttempt::keep`] (the spawn
/// failed), it refunds one attempt, so only spawned resolvers
/// consume budget; if that restore fails, the attempt stays consumed.
#[must_use = "dropping a reservation gives its attempt back"]
pub(crate) struct ReservedAttempt {
    work_dir: PathBuf,
    stage_id: String,
    kept: bool,
}

impl ReservedAttempt {
    /// Check the observed budget, then increment under the counter lock. Daemon
    /// reservations can overlap CLI admission while waiting for the stage lock.
    pub(super) fn record(work_dir: &Path, stage_id: &str, observed: u32) -> std::io::Result<Self> {
        #[cfg(test)]
        if REFUSED_RECORDING.with(|refused| refused.borrow().as_deref() == Some(work_dir)) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "injected resolver attempt write failure",
            ));
        }
        locked_dir_update(&attempts_dir(work_dir), || {
            // A stale preflight read must never overwrite another reservation.
            let count = merge_resolver_attempts(work_dir, stage_id);
            check_budget(stage_id, count.max(observed))?;
            atomic_write_locked(&attempts_file(work_dir, stage_id), &(count + 1).to_string())
        })
        .map_err(std::io::Error::other)?;
        Ok(Self {
            work_dir: work_dir.into(),
            stage_id: stage_id.into(),
            kept: false,
        })
    }

    /// The resolver spawned: its attempt stays recorded.
    pub(crate) fn keep(mut self) {
        self.kept = true;
    }
}

impl Drop for ReservedAttempt {
    fn drop(&mut self) {
        if self.kept {
            return;
        }
        let path = attempts_file(&self.work_dir, &self.stage_id);
        let restored = locked_dir_update(&attempts_dir(&self.work_dir), || {
            let count = recorded_attempts(&self.work_dir, &self.stage_id)
                .context("Unreadable merge resolver counter")?;
            match count {
                0 => Ok(()),
                1 => Ok(std::fs::remove_file(&path)?),
                count => atomic_write_locked(&path, &(count - 1).to_string()),
            }
        });
        if let Err(error) = restored {
            tracing::warn!(
                path = %path.display(),
                %error,
                "Failed to give back the attempt of a merge resolver that did not spawn; \
                 it stays consumed"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        attempts_dir, attempts_file, merge_resolver_attempts, ReservedAttempt,
        MAX_MERGE_RESOLVER_ATTEMPTS,
    };

    fn work_dir_with_count(count: &str) -> tempfile::TempDir {
        let work_dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(attempts_dir(work_dir.path())).unwrap();
        std::fs::write(attempts_file(work_dir.path(), "s"), count).unwrap();
        work_dir
    }

    #[test]
    fn max_merge_resolver_attempts_is_six() {
        assert_eq!(super::MAX_MERGE_RESOLVER_ATTEMPTS, 6);
    }

    #[test]
    fn a_missing_counter_reads_as_zero() {
        let work_dir = tempfile::tempdir().unwrap();
        assert_eq!(merge_resolver_attempts(work_dir.path(), "s"), 0);
    }

    #[test]
    fn a_recorded_counter_reads_back_up_to_the_cap() {
        let work_dir = work_dir_with_count("2\n");
        assert_eq!(merge_resolver_attempts(work_dir.path(), "s"), 2);
        let at_cap = work_dir_with_count(&MAX_MERGE_RESOLVER_ATTEMPTS.to_string());
        let count = merge_resolver_attempts(at_cap.path(), "s");
        assert_eq!(count, MAX_MERGE_RESOLVER_ATTEMPTS);
    }

    #[test]
    fn an_unparseable_counter_reads_as_the_cap() {
        let work_dir = work_dir_with_count("garbage");
        let count = merge_resolver_attempts(work_dir.path(), "s");
        assert_eq!(count, MAX_MERGE_RESOLVER_ATTEMPTS);
    }

    #[test]
    fn a_directory_at_the_counter_path_reads_as_the_cap() {
        let work_dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(attempts_file(work_dir.path(), "s")).unwrap();
        let count = merge_resolver_attempts(work_dir.path(), "s");
        assert_eq!(count, MAX_MERGE_RESOLVER_ATTEMPTS);
    }

    #[test]
    fn counter_refuses_links_fifo_and_oversized_input() {
        use std::os::unix::fs::symlink;
        let work = tempfile::tempdir().unwrap();
        let dir = attempts_dir(work.path());
        std::fs::create_dir(&dir).unwrap();
        let counter = attempts_file(work.path(), "s");
        let outside = work.path().join("outside");
        std::fs::write(&outside, "1").unwrap();
        symlink(&outside, &counter).unwrap();
        assert_eq!(
            merge_resolver_attempts(work.path(), "s"),
            MAX_MERGE_RESOLVER_ATTEMPTS
        );
        std::fs::remove_file(&counter).unwrap();
        nix::unistd::mkfifo(&counter, nix::sys::stat::Mode::S_IRUSR).unwrap();
        assert_eq!(
            merge_resolver_attempts(work.path(), "s"),
            MAX_MERGE_RESOLVER_ATTEMPTS
        );
        std::fs::remove_file(&counter).unwrap();
        std::fs::write(&counter, "1".repeat(129)).unwrap();
        assert_eq!(
            merge_resolver_attempts(work.path(), "s"),
            MAX_MERGE_RESOLVER_ATTEMPTS
        );
        std::fs::rename(&dir, work.path().join("real-dir")).unwrap();
        symlink(work.path().join("real-dir"), &dir).unwrap();
        assert_eq!(
            merge_resolver_attempts(work.path(), "s"),
            MAX_MERGE_RESOLVER_ATTEMPTS
        );
    }

    #[test]
    fn a_file_in_place_of_the_counter_dir_exhausts_budget_and_refuses_reservation() {
        let work_dir = tempfile::tempdir().unwrap();
        std::fs::write(attempts_dir(work_dir.path()), "not a directory").unwrap();
        assert_eq!(
            merge_resolver_attempts(work_dir.path(), "s"),
            MAX_MERGE_RESOLVER_ATTEMPTS
        );
        assert!(ReservedAttempt::record(work_dir.path(), "s", 0).is_err());
    }

    #[test]
    fn a_dropped_reservation_restores_the_count_it_replaced() {
        let work_dir = work_dir_with_count("1");
        let attempt = ReservedAttempt::record(work_dir.path(), "s", 1).unwrap();
        assert_eq!(merge_resolver_attempts(work_dir.path(), "s"), 2);
        drop(attempt);
        assert_eq!(merge_resolver_attempts(work_dir.path(), "s"), 1);

        let fresh = tempfile::tempdir().unwrap();
        drop(ReservedAttempt::record(fresh.path(), "s", 0).unwrap());
        assert!(!attempts_file(fresh.path(), "s").exists());
    }

    #[test]
    fn overlapping_reservations_refund_only_their_own_attempt() {
        let work = tempfile::tempdir().unwrap();
        let first = ReservedAttempt::record(work.path(), "s", 0).unwrap();
        let second = ReservedAttempt::record(work.path(), "s", 0).unwrap();
        assert_eq!(merge_resolver_attempts(work.path(), "s"), 2);
        drop(first);
        assert_eq!(merge_resolver_attempts(work.path(), "s"), 1);
        second.keep();
        assert_eq!(merge_resolver_attempts(work.path(), "s"), 1);
    }

    #[test]
    fn a_kept_reservation_stays_recorded() {
        let work_dir = tempfile::tempdir().unwrap();
        ReservedAttempt::record(work_dir.path(), "s", 0)
            .unwrap()
            .keep();
        assert_eq!(merge_resolver_attempts(work_dir.path(), "s"), 1);
    }
}
