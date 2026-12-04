//! Contracts `stop-steps-run-in-order` and `hosted-stop-exits-by-deadline`: the ordered stop
//! steps of [`Shutdown`] and the hosted planner's forced exit.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use super::deadline::{self, HOSTED_DEADLINE};
use crate::plan_server::shutdown::{Shutdown, ShutdownHook, ShutdownStep};

/// When each hook's drain started and ended, by hook name.
type Spans = Arc<Mutex<HashMap<&'static str, (Instant, Option<Instant>)>>>;

const WAIT: Duration = Duration::from_secs(10);

/// A hook that records its span in `spans` and sleeps `nap`, after running `inside`.
fn timed(
    name: &'static str,
    nap: Duration,
    spans: &Spans,
    inside: impl FnOnce() + Send + 'static,
) -> ShutdownHook {
    let spans = Arc::clone(spans);
    ShutdownHook {
        name,
        drain: Box::new(move || {
            spans.lock().unwrap().insert(name, (Instant::now(), None));
            inside();
            thread::sleep(nap);
            let mut spans = spans.lock().unwrap();
            let span = spans.get_mut(name).expect("the span started");
            span.1 = Some(Instant::now());
        }),
        abort: Box::new(|| {}),
    }
}

fn span(spans: &Spans, name: &str) -> (Instant, Instant) {
    let spans = spans.lock().unwrap();
    let (start, end) = spans
        .get(name)
        .unwrap_or_else(|| panic!("{name} never ran"));
    (
        *start,
        end.unwrap_or_else(|| panic!("{name} had not ended")),
    )
}

/// Registers FinishTurns, WritePendingText and Announce in that order; the WritePendingText
/// hook, which runs only after Announce ended, registers one more Announce hook.
fn register_steps(shutdown: &Arc<Shutdown>, spans: &Spans, late_at: &Arc<Mutex<Option<Instant>>>) {
    let short = Duration::from_millis(20);
    shutdown.register_step(
        ShutdownStep::FinishTurns,
        timed("finish", short, spans, || {}),
    );
    let (late_shutdown, late_spans, late_at) =
        (Arc::clone(shutdown), Arc::clone(spans), Arc::clone(late_at));
    let register_late = move || {
        *late_at.lock().unwrap() = Some(Instant::now());
        let late = timed("late announce", short, &late_spans, || {});
        late_shutdown.register_step(ShutdownStep::Announce, late);
    };
    let pending = timed("pending text", short, spans, register_late);
    shutdown.register_step(ShutdownStep::WritePendingText, pending);
    let announce = timed("announce", Duration::from_millis(150), spans, || {});
    shutdown.register_step(ShutdownStep::Announce, announce);
}

#[test]
fn stop_steps_run_in_order() {
    let shutdown = Arc::new(Shutdown::new());
    let spans: Spans = Arc::default();
    let late_at = Arc::new(Mutex::new(None));
    register_steps(&shutdown, &spans, &late_at);

    let handle = shutdown.begin(|_| {});
    let (joined_tx, joined_rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = handle.join();
        let _ = joined_tx.send(Instant::now());
    });
    let joined = joined_rx.recv_timeout(WAIT).expect("the join returned");

    let announce = span(&spans, "announce");
    let pending = span(&spans, "pending text");
    let finish = span(&spans, "finish");
    let late = span(&spans, "late announce");
    assert!(
        pending.0 >= announce.1,
        "WritePendingText started before Announce ended"
    );
    assert!(
        finish.0 >= pending.1,
        "FinishTurns started before WritePendingText ended"
    );
    assert!(
        joined >= finish.1,
        "the join returned before FinishTurns ended"
    );
    assert!(
        joined >= late.1,
        "the join returned before the late hook ended"
    );
    let registered = late_at
        .lock()
        .unwrap()
        .expect("the late hook was registered");
    assert!(
        late.0.duration_since(registered) < Duration::from_millis(100),
        "an Announce hook registered after Announce finished did not run at once"
    );
}

#[test]
fn hosted_stop_exits_by_deadline() {
    assert_eq!(HOSTED_DEADLINE, Duration::from_secs(25));

    let (codes_tx, codes) = mpsc::channel();
    let finished = Arc::new(AtomicBool::new(false));
    let _timer = deadline::arm(
        Duration::from_millis(200),
        finished,
        Box::new(move |code| {
            let _ = codes_tx.send(code);
        }),
    );
    assert_eq!(codes.recv_timeout(Duration::from_secs(1)), Ok(0));

    let (codes_tx, codes) = mpsc::channel();
    let finished = Arc::new(AtomicBool::new(false));
    let timer = deadline::arm(
        Duration::from_millis(200),
        Arc::clone(&finished),
        Box::new(move |code| {
            let _ = codes_tx.send(code);
        }),
    );
    thread::sleep(Duration::from_millis(50));
    finished.store(true, Ordering::SeqCst);
    let outcome = codes.recv_timeout(Duration::from_millis(600));
    assert!(
        outcome.is_err(),
        "exit ran after finished was set: {outcome:?}"
    );
    drop(timer);
}
