//! Lifecycle terminal lines.

use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};

use super::hosted::oplog::{self, OpEvent};

static HOSTED: AtomicBool = AtomicBool::new(false);

/// Switch the process's lifecycle output to the hosted operator log.
pub fn set_hosted() {
    HOSTED.store(true, Ordering::Relaxed);
}

/// Keep the lifecycle label, which precedes any message details.
pub fn hosted_note(text: &str) -> OpEvent {
    let label = text.split_once(": ").map_or(text, |(label, _)| label);
    OpEvent::Note {
        message: label.to_owned(),
    }
}

/// Print a timestamped lifecycle message and flush it immediately.
pub fn line(message: &str) {
    if HOSTED.load(Ordering::Relaxed) {
        oplog::emit(&hosted_note(message));
        return;
    }
    let mut stdout = io::stdout().lock();
    // A dead terminal (SIGHUP, closed pipe) must not panic the server: the
    // line is informational, so write and flush errors are ignored.
    let _ = writeln!(
        stdout,
        "{} {}",
        chrono::Local::now().format("%H:%M:%S"),
        message
    );
    let _ = stdout.flush();
}

/// Print startup lines to stdout. `println!` panics when the reader has gone away (`loom plan |
/// head`, a closed terminal), which would fail the project load, so errors are ignored.
pub fn print_lines<S: AsRef<str>>(lines: impl IntoIterator<Item = S>) {
    if HOSTED.load(Ordering::Relaxed) {
        for line in lines {
            oplog::emit(&hosted_note(line.as_ref()));
        }
        return;
    }
    let mut stdout = io::stdout().lock();
    write_lines(&mut stdout, lines);
}

pub(super) fn write_lines<S: AsRef<str>>(out: &mut impl Write, lines: impl IntoIterator<Item = S>) {
    for line in lines {
        let _ = writeln!(out, "{}", line.as_ref());
    }
    let _ = out.flush();
}

/// Make an untrusted value safe to embed in a lifecycle line.
pub fn safe(value: &str) -> String {
    crate::context::untrusted::inline_safe(value)
}
