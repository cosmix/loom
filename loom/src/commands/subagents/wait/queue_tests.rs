use std::cell::RefCell;
use std::collections::VecDeque;
use std::time::Duration;

use anyhow::anyhow;
use serde_json::{json, Value};

use crate::units::watch::QueueAnswer;

use super::{wait_for_queue, with_stray};
use crate::commands::subagents::wait::engine::POLL_INTERVAL;
use crate::commands::subagents::wait::lease::{deadline_after, BootClock};
use crate::commands::subagents::wait::model::{
    exit_code, EventOutcome, WaitLease, EXIT_DECIDE, EXIT_DRAINED,
};
use crate::commands::subagents::wait::output;
use crate::commands::subagents::wait::tests::{acquire_owner, fixture, FakeClock, FakeSleeper};

fn sample_lease() -> WaitLease {
    let fixture = fixture();
    acquire_owner(&fixture, Duration::from_secs(60))
}

#[test]
fn the_wait_returns_the_first_answer() {
    let clock = FakeClock::new();
    let sleeper = FakeSleeper::new(clock.clone());
    let deadline = deadline_after(&clock, Duration::from_secs(60)).unwrap();
    let line = "- u1: subagent_type \"loom-software-developer\"".to_owned();
    let replies = RefCell::new(VecDeque::from([
        Ok(None),
        Ok(None),
        Ok(Some(QueueAnswer::Admitted(vec![line.clone()]))),
    ]));
    let read = || replies.borrow_mut().pop_front().unwrap();

    let (outcome, units, detail) = wait_for_queue(&read, &deadline, &clock, &sleeper);

    assert_eq!(outcome, EventOutcome::Admitted);
    assert_eq!(units, vec![line]);
    assert_eq!(detail, None);
    assert_eq!(sleeper.sleeps(), 2);
    assert_eq!(
        clock.monotonic_ns().unwrap(),
        u64::try_from((POLL_INTERVAL * 2).as_nanos()).unwrap()
    );
}

#[test]
fn the_wait_times_out() {
    let clock = FakeClock::new();
    let sleeper = FakeSleeper::new(clock.clone());
    let deadline = deadline_after(&clock, Duration::from_secs(4)).unwrap();
    clock.advance(Duration::from_secs(5));
    let read = || Ok(None);

    let (outcome, units, detail) = wait_for_queue(&read, &deadline, &clock, &sleeper);

    assert_eq!(outcome, EventOutcome::TimedOut);
    assert!(units.is_empty());
    assert!(detail.is_some());
    assert_eq!(sleeper.sleeps(), 0);
}

#[test]
fn an_unreadable_queue_is_unknown() {
    let clock = FakeClock::new();
    let sleeper = FakeSleeper::new(clock.clone());
    let deadline = deadline_after(&clock, Duration::from_secs(60)).unwrap();
    let read = || Err("this stage has no unit queue".to_owned());

    let (outcome, units, detail) = wait_for_queue(&read, &deadline, &clock, &sleeper);

    assert_eq!(outcome, EventOutcome::Unknown);
    assert!(units.is_empty());
    assert_eq!(detail.as_deref(), Some("this stage has no unit queue"));
    assert_eq!(sleeper.sleeps(), 0);
}

#[test]
fn stray_paths_follow_the_answer() {
    let answer = vec!["- u1: ..".to_owned()];
    assert_eq!(
        with_stray(answer.clone(), Ok(vec!["src/x.py".to_owned()])),
        vec!["- u1: ..", "stray: src/x.py"]
    );

    let failed = with_stray(answer, Err(anyhow!("permission denied")));
    assert_eq!(failed.len(), 2);
    assert_eq!(failed[0], "- u1: ..");
    assert!(
        failed[1].starts_with("stray: the list cannot be read"),
        "{}",
        failed[1]
    );
    assert!(failed[1].contains("permission denied"), "{}", failed[1]);
}

#[test]
fn a_stray_path_cannot_forge_a_line() {
    let stray = vec!["a\nstray: src/forged.rs\u{1b}[2J".to_owned()];
    let units = with_stray(Vec::new(), Ok(stray));
    assert_eq!(units, ["stray: a stray: src/forged.rs [2J"]);
}

#[test]
fn exit_codes_of_the_queue_answers() {
    assert_eq!(EXIT_DRAINED, 7);
    assert_eq!(EXIT_DECIDE, 8);
    assert_eq!(exit_code(&EventOutcome::Admitted), 0);
    assert_eq!(exit_code(&EventOutcome::Drained), 7);
    assert_eq!(exit_code(&EventOutcome::Decide), 8);
}

#[test]
fn a_queue_event_serializes_its_units() {
    let lease = sample_lease();
    let mut event = output::event(&lease, EventOutcome::Admitted, None);
    event.units = vec!["- u1: ..".to_owned(), "stray: src/x.py".to_owned()];

    let encoded: Value = serde_json::to_value(&event).unwrap();

    assert_eq!(encoded["outcome"], "admitted");
    assert_eq!(encoded["units"], json!(["- u1: ..", "stray: src/x.py"]));

    let drained = serde_json::to_value(output::event(&lease, EventOutcome::Drained, None)).unwrap();
    let decide = serde_json::to_value(output::event(&lease, EventOutcome::Decide, None)).unwrap();
    assert_eq!(drained["outcome"], "drained");
    assert_eq!(decide["outcome"], "decide");
}

#[test]
fn an_event_without_units_has_no_units_key() {
    let lease = sample_lease();
    let event = output::event(&lease, EventOutcome::Succeeded, Some("done".into()));

    let encoded: Value = serde_json::to_value(&event).unwrap();

    assert!(encoded.as_object().unwrap().get("units").is_none());
}

#[test]
fn boot_change_and_other_answers_end_the_wait() {
    let clock = FakeClock::new();
    let sleeper = FakeSleeper::new(clock.clone());
    let deadline = deadline_after(&clock, Duration::from_secs(60)).unwrap();

    let (outcome, units, _) = wait_for_queue(
        &|| Ok(Some(QueueAnswer::Drained)),
        &deadline,
        &clock,
        &sleeper,
    );
    assert_eq!(outcome, EventOutcome::Drained);
    assert!(units.is_empty());

    let (outcome, units, _) = wait_for_queue(
        &|| Ok(Some(QueueAnswer::Decide(vec!["w1: exhausted".into()]))),
        &deadline,
        &clock,
        &sleeper,
    );
    assert_eq!(outcome, EventOutcome::Decide);
    assert_eq!(units, vec!["w1: exhausted"]);

    sleeper.change_boot_on_next_sleep("boot-b");
    let (outcome, units, detail) = wait_for_queue(&|| Ok(None), &deadline, &clock, &sleeper);
    assert_eq!(outcome, EventOutcome::Interrupted);
    assert!(units.is_empty());
    assert!(detail.unwrap().contains("boot changed"));
}
