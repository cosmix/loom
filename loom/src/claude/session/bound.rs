//! The no-progress bound of a foreground Claude session.
//!
//! Loom cannot see a foreground session's output (stdio is inherited), so
//! progress is read from two places: the transcript files Claude Code writes
//! under `~/.claude/projects/<slug>/`, and, on a terminal, the access time of
//! the stdin tty device (a read of the terminal is a keystroke). The tty
//! modification time is never read: it changes on Claude's own redraw.

use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use crate::claude::idle::{newest_mtime_under, IdleClock, MtimeWatch};
use crate::provider_data::resolve::{project_slug, projects_root};

/// How often a real Claude session's progress signals are probed.
const CLAUDE_PROBE_EVERY: Duration = Duration::from_secs(5);

/// The limit and progress sources bounding one foreground session.
#[derive(Debug, Clone)]
pub(super) struct StepBound {
    limit: Duration,
    transcripts: Vec<PathBuf>,
    tty: Option<PathBuf>,
    /// Stdin is a terminal, whether or not its device path is known.
    pub(super) on_terminal: bool,
    probe_every: Duration,
}

impl StepBound {
    /// A bound of `limit` without progress, read from the `transcripts`
    /// directories and the `tty` device (`Some` means stdin is a terminal),
    /// probed every `probe_every`.
    pub(super) fn new(
        limit: Duration,
        transcripts: Vec<PathBuf>,
        tty: Option<PathBuf>,
        probe_every: Duration,
    ) -> StepBound {
        StepBound {
            limit,
            transcripts,
            on_terminal: tty.is_some(),
            tty,
            probe_every,
        }
    }

    /// The bound of a real Claude session started in `cwd`: the transcript
    /// directory for both the canonical and the given `cwd` (Claude Code slugs
    /// the path it sees, which may still hold symlinks), and the stdin tty.
    pub(super) fn for_claude_session(limit: Duration, cwd: &Path) -> StepBound {
        let on_terminal = std::io::stdin().is_terminal();
        let tty = on_terminal
            .then(|| nix::unistd::ttyname(std::io::stdin()).ok())
            .flatten();
        let mut bound = StepBound::new(limit, transcript_dirs(cwd), tty, CLAUDE_PROBE_EVERY);
        bound.on_terminal = on_terminal;
        bound
    }

    /// Start watching a session spawned at `started` (monotonic) and
    /// `spawned_at` (wall clock, for file times).
    pub(super) fn start(&self, started: Instant, spawned_at: SystemTime) -> Probe<'_> {
        Probe {
            bound: self,
            clock: IdleClock::new(self.limit, started),
            watch: MtimeWatch::new(),
            spawned_at,
            seen: false,
            next_probe: started,
        }
    }
}

/// The transcript directories Claude Code may use for `cwd`, deduplicated;
/// empty when the home directory is unknown.
fn transcript_dirs(cwd: &Path) -> Vec<PathBuf> {
    let Some(root) = projects_root() else {
        return Vec::new();
    };
    let canonical = cwd.canonicalize().unwrap_or_else(|_| cwd.to_path_buf());
    let mut dirs = vec![root.join(project_slug(&canonical))];
    let given = root.join(project_slug(cwd));
    if !dirs.contains(&given) {
        dirs.push(given);
    }
    dirs
}

/// The running state of a [`StepBound`] over one session.
pub(super) struct Probe<'a> {
    bound: &'a StepBound,
    clock: IdleClock,
    watch: MtimeWatch,
    spawned_at: SystemTime,
    /// A transcript directory existed at some probe.
    seen: bool,
    next_probe: Instant,
}

impl Probe<'_> {
    /// `Some(idle)` exactly when the bound has expired at `now`.
    ///
    /// The signals are read every `probe_every`, and again whenever the clock
    /// reads expired: the limit may be shorter than the probe interval, and a
    /// session is never declared idle on a stale reading.
    pub(super) fn poll(&mut self, now: Instant) -> Option<Duration> {
        if now >= self.next_probe || self.clock.expired(now) {
            self.probe(now);
        }
        let observable = self.seen || !self.bound.on_terminal;
        (observable && self.clock.expired(now)).then(|| self.clock.idle(now))
    }

    fn probe(&mut self, now: Instant) {
        self.next_probe = now + self.bound.probe_every;
        let mut newest = self.tty_read_time();
        for dir in self.bound.transcripts.iter().filter(|dir| dir.is_dir()) {
            self.seen = true;
            newest = newest.max(newest_mtime_under(dir, self.spawned_at));
        }
        if self.watch.advanced(newest) {
            self.clock.progress(now);
        }
    }

    /// The tty's access time when it is not older than the spawn. Its
    /// modification time is Claude's own redraw and never counts.
    fn tty_read_time(&self) -> Option<SystemTime> {
        let tty = self.bound.tty.as_deref()?;
        let accessed = std::fs::metadata(tty).and_then(|m| m.accessed()).ok()?;
        (accessed >= self.spawned_at).then_some(accessed)
    }
}
