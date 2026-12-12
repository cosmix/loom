//! The no-progress clock and modification-time probes shared by the bounded session drivers.

use std::fs::{self, DirEntry};
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

/// How deep below the scanned directory a transcript may sit.
const MAX_DEPTH: usize = 3;
/// How many directory entries one scan examines; the newest found so far is returned past it.
const MAX_ENTRIES: usize = 20_000;

/// Measures how long a step has gone without progress, on the monotonic clock.
pub(crate) struct IdleClock {
    limit: Duration,
    last_progress: Instant,
    paused: bool,
}

impl IdleClock {
    /// A running clock whose last progress is `now`.
    pub(crate) fn new(limit: Duration, now: Instant) -> IdleClock {
        IdleClock {
            limit,
            last_progress: now,
            paused: false,
        }
    }

    /// Records progress at `now`; an instant before the last progress changes nothing.
    pub(crate) fn progress(&mut self, now: Instant) {
        self.last_progress = self.last_progress.max(now);
    }

    /// Stops counting: the clock reports no idle time and cannot expire until resumed.
    pub(crate) fn pause(&mut self) {
        self.paused = true;
    }

    /// Starts counting again from `now`.
    pub(crate) fn resume(&mut self, now: Instant) {
        self.paused = false;
        self.last_progress = now;
    }

    /// Time since the last progress; zero while paused or when `now` is earlier than it.
    pub(crate) fn idle(&self, now: Instant) -> Duration {
        if self.paused {
            return Duration::ZERO;
        }
        now.saturating_duration_since(self.last_progress)
    }

    /// Whether the clock is running and the idle time has reached the limit.
    pub(crate) fn expired(&self, now: Instant) -> bool {
        !self.paused && self.idle(now) >= self.limit
    }
}

/// Remembers the newest modification time seen, to tell new activity from old.
pub(crate) struct MtimeWatch {
    newest: Option<SystemTime>,
}

impl MtimeWatch {
    /// A watch that has seen nothing yet.
    pub(crate) fn new() -> MtimeWatch {
        MtimeWatch { newest: None }
    }

    /// Whether `newest` is later than every value passed before.
    pub(crate) fn advanced(&mut self, newest: Option<SystemTime>) -> bool {
        let advanced = newest > self.newest;
        if advanced {
            self.newest = newest;
        }
        advanced
    }
}

/// The latest modification time among the regular files in `paths`.
///
/// Symlinks, directories and paths that cannot be read are skipped.
pub(crate) fn newest_mtime<'a>(paths: impl IntoIterator<Item = &'a Path>) -> Option<SystemTime> {
    paths
        .into_iter()
        .filter_map(|path| fs::symlink_metadata(path).ok())
        .filter(|metadata| metadata.is_file())
        .filter_map(|metadata| metadata.modified().ok())
        .max()
}

/// The latest modification time, at or after `since`, among the `*.jsonl` files under `dir`.
///
/// The scan reaches three levels below `dir`, follows no symlink below `dir` and examines a
/// limited number of entries. It enters a subdirectory that changed at or after `since`, or
/// whose sibling `<name>.jsonl` did (a resumed session appends to that file while its old
/// directories keep their times), and then every directory below it.
pub(crate) fn newest_mtime_under(dir: &Path, since: SystemTime) -> Option<SystemTime> {
    let mut scan = Scan {
        since,
        remaining: MAX_ENTRIES,
        newest: None,
    };
    scan.walk(dir, 1, false);
    scan.newest
}

/// The state of one [`newest_mtime_under`] walk.
struct Scan {
    since: SystemTime,
    remaining: usize,
    newest: Option<SystemTime>,
}

impl Scan {
    /// Examines the entries of `dir`, which sit `depth` levels below the scanned root;
    /// `resumed` says a live sibling transcript was found on the way down.
    fn walk(&mut self, dir: &Path, depth: usize, resumed: bool) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries {
            if self.remaining == 0 {
                return;
            }
            self.remaining -= 1;
            if let Ok(entry) = entry {
                self.visit(&entry, depth, resumed);
            }
        }
    }

    /// Counts a recent transcript file or descends into a directory that may hold one.
    fn visit(&mut self, entry: &DirEntry, depth: usize, resumed: bool) {
        // `DirEntry::metadata` describes a symlink itself, so links are neither.
        let Ok(metadata) = entry.metadata() else {
            return;
        };
        let Ok(modified) = metadata.modified() else {
            return;
        };
        let recent = modified >= self.since;
        let path = entry.path();
        if metadata.is_dir() && depth < MAX_DEPTH {
            let resumed = resumed || self.has_recent_sibling(&path);
            if recent || resumed {
                self.walk(&path, depth + 1, resumed);
            }
        } else if recent && metadata.is_file() && path.extension().is_some_and(|ext| ext == "jsonl")
        {
            self.newest = self.newest.max(Some(modified));
        }
    }

    /// Whether the regular file `<dir>.jsonl` changed at or after `since`.
    fn has_recent_sibling(&self, dir: &Path) -> bool {
        let mut sibling = dir.as_os_str().to_owned();
        sibling.push(".jsonl");
        newest_mtime([Path::new(&sibling)]).is_some_and(|modified| modified >= self.since)
    }
}

/// `limit` in whole minutes when it is a positive multiple of one, else in whole seconds.
pub(crate) fn describe(limit: Duration) -> String {
    let seconds = limit.as_secs();
    let (count, unit) = if seconds >= 60 && seconds.is_multiple_of(60) {
        (seconds / 60, "minute")
    } else {
        (seconds, "second")
    };
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {unit}{plural}")
}

/// A step that was stopped because it made no progress for the configured bound.
#[derive(Debug)]
pub(crate) struct StepStalled {
    /// What was running, as the subject of the error message.
    pub(crate) step: String,
    /// How long it had made no progress.
    pub(crate) idle: Duration,
}

impl std::fmt::Display for StepStalled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} made no progress for {} (pressure.step_timeout_secs); it was stopped",
            self.step,
            describe(self.idle)
        )
    }
}

impl std::error::Error for StepStalled {}

#[cfg(test)]
mod tests;
