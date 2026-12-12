//! The no-progress bound on one Codex attempt.
//!
//! The runner thread owns the attempt's `Child`, so it is the one place that can
//! both stop a silent attempt and say why. Progress is the attempt's log changing:
//! growing, or being re-created, moves its modification time forward.

use std::io;
use std::path::Path;
use std::process::{Child, ExitStatus};
use std::thread;
use std::time::{Duration, Instant};

use crate::claude::idle::{newest_mtime, IdleClock, MtimeWatch, StepStalled};

/// How often the attempt is checked for exit.
const POLL: Duration = Duration::from_millis(200);
/// How often the log is checked for progress while the clock has not expired.
const PROBE_EVERY: Duration = Duration::from_secs(2);

/// How one attempt ended.
pub(super) enum Attempt {
    /// The attempt exited on its own (or was stopped from outside the runner).
    Exited(ExitStatus),
    /// The attempt's log made no progress for the limit; its group was killed and reaped.
    Stalled,
}

/// Wait for `child`, stopping it once `log_path` shows no progress for `limit`.
///
/// Exit is checked before expiry on every tick, so an attempt that exits in the
/// tick its bound would expire is `Exited`. A stalled attempt's process group is
/// killed while its leader is still unreaped, so the group id cannot be recycled
/// before the signal lands, and only then is the leader reaped.
pub(super) fn wait_attempt(
    child: &mut Child,
    log_path: &Path,
    limit: Duration,
) -> io::Result<Attempt> {
    let mut progress = LogProgress::new(log_path, limit);
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Attempt::Exited(status));
        }
        if progress.stalled(Instant::now()) {
            crate::process::kill_group(child);
            child.wait()?;
            return Ok(Attempt::Stalled);
        }
        thread::sleep(POLL);
    }
}

/// The exit status of an attempt that exited, or the run's `StepStalled` error
/// for one that stalled. A stalled attempt never reaches the unavailable-model
/// check, even when its log holds that line: a hung attempt is still hung, so no
/// fallback model starts.
pub(super) fn exit_status(attempt: Attempt, limit: Duration) -> anyhow::Result<ExitStatus> {
    match attempt {
        Attempt::Exited(status) => Ok(status),
        Attempt::Stalled => Err(anyhow::Error::new(StepStalled {
            step: "codex".to_owned(),
            idle: limit,
        })),
    }
}

/// The idle clock fed by the attempt's log modification time.
struct LogProgress<'a> {
    log_path: &'a Path,
    clock: IdleClock,
    watch: MtimeWatch,
    probed: Instant,
}

impl<'a> LogProgress<'a> {
    /// Start the clock now. The log as it stands (created by the spawn) is the
    /// baseline, so its creation alone never counts as progress.
    fn new(log_path: &'a Path, limit: Duration) -> Self {
        let now = Instant::now();
        let mut watch = MtimeWatch::new();
        let _ = watch.advanced(newest_mtime([log_path]));
        Self {
            log_path,
            clock: IdleClock::new(limit, now),
            watch,
            probed: now,
        }
    }

    /// Whether the bound has expired at `now`. A clock that would expire is
    /// probed once more first, so a limit shorter than the probe interval never
    /// stops an attempt whose log changed since the last probe.
    fn stalled(&mut self, now: Instant) -> bool {
        if now.duration_since(self.probed) >= PROBE_EVERY || self.clock.expired(now) {
            self.probed = now;
            if self.watch.advanced(newest_mtime([self.log_path])) {
                self.clock.progress(now);
            }
        }
        self.clock.expired(now)
    }
}

#[cfg(test)]
mod tests;
