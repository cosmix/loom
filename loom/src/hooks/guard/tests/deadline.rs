//! The guard deadline's watchdog.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::hooks::guard::deadline::Watchdog;

#[test]
fn an_answer_before_the_deadline_disarms_it() {
    let (fired, expired) = mpsc::channel();
    let started = Instant::now();
    let watchdog = Watchdog::arm(Duration::from_secs(30), move || {
        let _ = fired.send(());
    });
    assert!(watchdog.answer());
    assert!(started.elapsed() < Duration::from_secs(5));
    assert!(expired.try_recv().is_err());
}

#[test]
fn a_guard_past_the_deadline_loses_the_answer() {
    let (fired, expired) = mpsc::channel();
    let watchdog = Watchdog::arm(Duration::from_millis(20), move || {
        let _ = fired.send(());
    });
    assert!(expired.recv_timeout(Duration::from_secs(10)).is_ok());
    assert!(!watchdog.answer());
}

#[test]
fn a_dropped_watchdog_never_fires() {
    let (fired, expired) = mpsc::channel();
    drop(Watchdog::arm(Duration::from_millis(50), move || {
        let _ = fired.send(());
    }));
    assert!(expired.recv_timeout(Duration::from_millis(300)).is_err());
}
