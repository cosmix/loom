//! The hosted planner's time limit from the first stop signal.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub const HOSTED_DEADLINE: Duration = Duration::from_secs(25);

pub fn arm(
    after: Duration,
    finished: Arc<AtomicBool>,
    exit: Box<dyn FnOnce(i32) + Send>,
) -> JoinHandle<()> {
    let start = Instant::now();
    thread::spawn(move || {
        while !finished.load(Ordering::Acquire) {
            let remaining = after.saturating_sub(start.elapsed());
            if remaining.is_zero() {
                exit(0);
                return;
            }
            thread::park_timeout(remaining);
        }
    })
}
