//! Queue behaviour beyond the contract: a busy slot, a start that fails, a recheck beside a
//! waiting sort, a sort that decides nothing, a late end and a shutdown.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::{
    Requested, SortFinish, SortMode, SortPhase, SortQueue, SortSetting, SortSpawner, Trigger,
};
use crate::plan_session::bridge::BridgeError;

#[derive(Default)]
struct Fake {
    /// The error the next starts answer: `Some(true)` busy, `Some(false)` any other.
    refuse: Mutex<Option<bool>>,
    starts: Mutex<Vec<(String, bool)>>,
    stops: Mutex<Vec<String>>,
    finished: Mutex<Vec<String>>,
    changed: Mutex<Vec<String>>,
    outcome: Mutex<Option<SortFinish>>,
}

impl SortSpawner for Fake {
    fn start_sort(&self, feature: &str, _ids: &[String], mode: SortMode) -> anyhow::Result<String> {
        match *self.refuse.lock().unwrap() {
            Some(true) => return Err(BridgeError::Busy("a background session is running").into()),
            Some(false) => anyhow::bail!("no claude binary"),
            None => {}
        }
        let mut starts = self.starts.lock().unwrap();
        starts.push((feature.to_owned(), matches!(mode, SortMode::Recheck)));
        Ok(format!("s-{}", starts.len()))
    }

    fn stop(&self, session: &str) {
        self.stops.lock().unwrap().push(session.to_owned());
    }

    fn finish(&self, session: &str) -> SortFinish {
        self.finished.lock().unwrap().push(session.to_owned());
        let outcome = self.outcome.lock().unwrap().clone();
        outcome.unwrap_or(SortFinish::NoResult)
    }

    fn changed(&self, feature: &str) {
        self.changed.lock().unwrap().push(feature.to_owned());
    }
}

/// An `auto` queue where every feature has one unsorted entry, and the clock it reads.
fn queue() -> (Arc<Fake>, SortQueue, Arc<Mutex<Instant>>) {
    let fake = Arc::new(Fake::default());
    let now = Arc::new(Mutex::new(Instant::now()));
    let clock = now.clone();
    let queue = SortQueue::new(
        fake.clone(),
        Box::new(|| SortSetting::Auto),
        Box::new(|_| vec!["F-1".to_owned()]),
        Box::new(|_| vec!["F-1".to_owned(), "F-2".to_owned()]),
        Box::new(move || *clock.lock().unwrap()),
    );
    (fake, queue, now)
}

fn phase(queue: &SortQueue, feature: &str) -> (SortPhase, Option<String>) {
    let state = queue.state(feature);
    (state.state, state.detail)
}

fn failed(detail: &str) -> (SortPhase, Option<String>) {
    (SortPhase::Failed, Some(detail.to_owned()))
}

fn starts(fake: &Fake) -> Vec<(String, bool)> {
    fake.starts.lock().unwrap().clone()
}

#[test]
fn a_busy_start_waits_for_the_freed_slot() {
    let (fake, queue, _) = queue();
    *fake.refuse.lock().unwrap() = Some(true);
    assert_eq!(
        queue.request("alpha", Trigger::TraceLoad),
        Requested::Queued
    );
    assert_eq!(phase(&queue, "alpha"), (SortPhase::Queued, None));

    *fake.refuse.lock().unwrap() = None;
    queue.background_slot_freed();
    assert_eq!(starts(&fake), [("alpha".to_owned(), false)]);
    assert_eq!(phase(&queue, "alpha"), (SortPhase::Running, None));
    assert_eq!(*fake.changed.lock().unwrap(), ["alpha", "alpha"]);
}

#[test]
fn a_start_error_other_than_busy_fails_and_latches() {
    let (fake, queue, _) = queue();
    *fake.refuse.lock().unwrap() = Some(false);
    let refused = Requested::Refused("no session could start".to_owned());
    assert_eq!(queue.request("alpha", Trigger::SortNow), refused);
    assert_eq!(phase(&queue, "alpha"), failed("no session could start"));
    assert_eq!(*fake.changed.lock().unwrap(), ["alpha"]);

    *fake.refuse.lock().unwrap() = None;
    assert_eq!(
        queue.request("alpha", Trigger::TraceLoad),
        Requested::Ignored
    );
    assert!(starts(&fake).is_empty());
}

#[test]
fn a_finished_plan_queues_its_recheck_behind_a_waiting_sort() {
    let (fake, queue, _) = queue();
    queue.request("alpha", Trigger::TraceLoad);
    queue.request("beta", Trigger::TraceLoad);
    assert_eq!(queue.request("beta", Trigger::PlanDone), Requested::Queued);
    assert_eq!(queue.request("beta", Trigger::PlanDone), Requested::Queued);

    queue.session_ended("s-1");
    queue.session_ended("s-2");
    queue.session_ended("s-3");
    let expected = [
        ("alpha".to_owned(), false),
        ("beta".to_owned(), false),
        ("beta".to_owned(), true),
    ];
    assert_eq!(
        starts(&fake),
        expected,
        "the waiting sort, then one recheck"
    );
}

#[test]
fn a_sort_now_during_a_recheck_runs_after_it() {
    let (fake, queue, _) = queue();
    queue.request("alpha", Trigger::PlanDone);
    assert_eq!(queue.request("alpha", Trigger::SortNow), Requested::Queued);
    assert_eq!(queue.request("alpha", Trigger::SortNow), Requested::Ignored);

    queue.session_ended("s-1");
    let expected = [("alpha".to_owned(), true), ("alpha".to_owned(), false)];
    assert_eq!(starts(&fake), expected);
}

#[test]
fn a_sort_now_behind_a_waiting_recheck_is_kept() {
    let (fake, queue, _) = queue();
    queue.request("alpha", Trigger::TraceLoad);
    queue.request("beta", Trigger::PlanDone);
    assert_eq!(queue.request("beta", Trigger::SortNow), Requested::Queued);

    queue.session_ended("s-1");
    queue.session_ended("s-2");
    let expected = [
        ("alpha".to_owned(), false),
        ("beta".to_owned(), true),
        ("beta".to_owned(), false),
    ];
    assert_eq!(starts(&fake), expected);
}

#[test]
fn a_tick_starts_a_sort_that_no_session_end_would_wake() {
    let (fake, queue, _) = queue();
    *fake.refuse.lock().unwrap() = Some(true);
    queue.request("alpha", Trigger::TraceLoad);
    queue.tick();
    assert_eq!(phase(&queue, "alpha"), (SortPhase::Queued, None));

    *fake.refuse.lock().unwrap() = None;
    queue.tick();

    assert_eq!(starts(&fake), [("alpha".to_owned(), false)]);
    assert_eq!(phase(&queue, "alpha"), (SortPhase::Running, None));
}

#[test]
fn a_recheck_of_the_running_feature_follows_its_run() {
    let (fake, queue, _) = queue();
    queue.request("alpha", Trigger::TraceLoad);
    assert_eq!(queue.request("alpha", Trigger::PlanDone), Requested::Queued);
    assert_eq!(queue.request("alpha", Trigger::PlanDone), Requested::Queued);
    assert_eq!(phase(&queue, "alpha"), (SortPhase::Running, None));

    *fake.refuse.lock().unwrap() = Some(true);
    queue.session_ended("s-1");
    assert_eq!(phase(&queue, "alpha"), (SortPhase::Queued, None));
    *fake.refuse.lock().unwrap() = None;
    queue.background_slot_freed();
    queue.session_ended("s-2");
    assert_eq!(starts(&fake).len(), 2, "one recheck for two finished plans");
    assert!(starts(&fake)[1].1);
}

#[test]
fn a_sort_that_applies_and_refuses_nothing_has_decided_nothing() {
    let (fake, queue, _) = queue();
    *fake.outcome.lock().unwrap() = Some(SortFinish::Applied {
        applied: 0,
        refused: 0,
    });
    queue.request("alpha", Trigger::TraceLoad);
    queue.session_ended("s-1");
    assert_eq!(phase(&queue, "alpha"), failed("the sort decided nothing"));
}

#[test]
fn a_timed_out_sort_is_finished_once_and_changes_nothing() {
    let (fake, queue, now) = queue();
    queue.request("alpha", Trigger::TraceLoad);
    *now.lock().unwrap() += Duration::from_secs(20 * 60);
    queue.tick();
    let announced = fake.changed.lock().unwrap().len();

    queue.session_ended("s-1");
    queue.session_ended("s-1");
    assert_eq!(*fake.finished.lock().unwrap(), ["s-1"]);
    assert_eq!(phase(&queue, "alpha"), failed("the sort timed out"));
    assert_eq!(fake.changed.lock().unwrap().len(), announced);
}

#[test]
fn a_session_that_failed_without_a_result_says_why() {
    let (_, queue, _) = queue();
    queue.request("alpha", Trigger::TraceLoad);

    let why = "the session could not start: cannot record ~/x as trusted";
    queue.session_failed("s-1", why);

    assert_eq!(phase(&queue, "alpha"), failed(why));
}

#[test]
fn a_failed_session_that_left_a_result_is_judged_by_its_result() {
    let (fake, queue, _) = queue();
    *fake.outcome.lock().unwrap() = Some(SortFinish::Applied {
        applied: 1,
        refused: 0,
    });
    queue.request("alpha", Trigger::TraceLoad);

    queue.session_failed("s-1", "the session failed: it stopped");

    assert_eq!(phase(&queue, "alpha"), (SortPhase::Idle, None));
}

#[test]
fn a_result_the_ledger_could_not_take_is_not_called_unreadable() {
    let (fake, queue, _) = queue();
    *fake.outcome.lock().unwrap() = Some(SortFinish::Unapplied("lock busy".to_owned()));
    queue.request("alpha", Trigger::TraceLoad);
    queue.session_ended("s-1");
    let unapplied = "the result could not be written to the ledger";
    assert_eq!(phase(&queue, "alpha"), failed(unapplied));

    *fake.outcome.lock().unwrap() = Some(SortFinish::Malformed("not json".to_owned()));
    queue.request("alpha", Trigger::SortNow);
    queue.session_ended("s-2");
    assert_eq!(
        phase(&queue, "alpha"),
        failed("the result could not be read")
    );
}

#[test]
fn an_unreadable_setting_is_off_and_says_so() {
    let fake = Arc::new(Fake::default());
    let queue = SortQueue::new(
        fake.clone(),
        Box::new(|| SortSetting::Unreadable),
        Box::new(|_| vec!["F-1".to_owned()]),
        Box::new(|_| vec!["F-1".to_owned()]),
        Box::new(Instant::now),
    );
    let unreadable = "the setting plan.findings_sort could not be read";

    assert_eq!(
        phase(&queue, "alpha"),
        (SortPhase::Off, Some(unreadable.to_owned()))
    );
    let refused = Requested::Refused(unreadable.to_owned());
    assert_eq!(queue.request("alpha", Trigger::SortNow), refused);
    for trigger in [Trigger::TraceLoad, Trigger::PlanDone] {
        assert_eq!(queue.request("alpha", trigger), Requested::Ignored);
    }
    assert!(starts(&fake).is_empty());
}

#[test]
fn a_timed_out_sort_whose_late_result_is_applied_no_longer_reads_timed_out() {
    let (fake, queue, now) = queue();
    queue.request("alpha", Trigger::TraceLoad);
    *now.lock().unwrap() += Duration::from_secs(20 * 60);
    queue.tick();
    assert_eq!(phase(&queue, "alpha"), failed("the sort timed out"));
    *fake.outcome.lock().unwrap() = Some(SortFinish::Applied {
        applied: 1,
        refused: 0,
    });
    fake.changed.lock().unwrap().clear();

    queue.session_ended("s-1");

    let late = "the sort timed out; its late result was applied";
    assert_eq!(phase(&queue, "alpha"), failed(late));
    assert_eq!(*fake.changed.lock().unwrap(), ["alpha"]);
}

#[test]
fn a_late_result_that_leaves_nothing_unsorted_clears_the_failure() {
    let fake = Arc::new(Fake::default());
    let now = Arc::new(Mutex::new(Instant::now()));
    let unsorted = Arc::new(Mutex::new(vec!["F-1".to_owned()]));
    let (clock, left) = (now.clone(), unsorted.clone());
    let queue = SortQueue::new(
        fake.clone(),
        Box::new(|| SortSetting::Auto),
        Box::new(move |_| left.lock().unwrap().clone()),
        Box::new(|_| Vec::new()),
        Box::new(move || *clock.lock().unwrap()),
    );
    queue.request("alpha", Trigger::TraceLoad);
    *now.lock().unwrap() += Duration::from_secs(20 * 60);
    queue.tick();
    *fake.outcome.lock().unwrap() = Some(SortFinish::Applied {
        applied: 1,
        refused: 0,
    });
    unsorted.lock().unwrap().clear();

    queue.session_ended("s-1");

    assert_eq!(phase(&queue, "alpha"), (SortPhase::Idle, None));
}

#[test]
fn shutdown_stops_the_running_sort_and_accepts_nothing_more() {
    let (fake, queue, _) = queue();
    queue.request("alpha", Trigger::TraceLoad);
    queue.request("beta", Trigger::TraceLoad);
    fake.changed.lock().unwrap().clear();

    queue.shutdown();
    assert_eq!(*fake.stops.lock().unwrap(), ["s-1"]);
    assert_eq!(*fake.changed.lock().unwrap(), ["alpha", "beta"]);
    assert_eq!(phase(&queue, "beta"), (SortPhase::Idle, None));
    assert_eq!(queue.request("beta", Trigger::SortNow), Requested::Ignored);
    queue.background_slot_freed();
    assert_eq!(starts(&fake).len(), 1);
}

#[test]
fn a_recheck_never_holds_a_page_load_back_from_the_unsorted_entries() {
    let applied = SortFinish::Applied {
        applied: 2,
        refused: 0,
    };
    let refused = SortFinish::Applied {
        applied: 1,
        refused: 1,
    };
    for outcome in [applied, refused, SortFinish::NoResult] {
        let (fake, queue, _) = queue();
        *fake.outcome.lock().unwrap() = Some(outcome.clone());
        queue.request("alpha", Trigger::PlanDone);
        queue.session_ended("s-1");

        let answer = queue.request("alpha", Trigger::TraceLoad);

        assert_eq!(answer, Requested::Started, "after {outcome:?}");
        assert_eq!(starts(&fake)[1], ("alpha".to_owned(), false));
    }
}
