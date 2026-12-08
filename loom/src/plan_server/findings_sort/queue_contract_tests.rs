//! Contracts of the findings sort queue, driven through the API pinned in the sorter brief
//! ("Pinned queue API"), reached from `plan_server::findings_sort`: one sort at a time, the
//! `plan.findings_sort` setting, no retry of a failed attempt by a page load, a time limit, and
//! every eligible id sent in batches of at most 40 without resending a refused one.

use std::collections::{HashMap, VecDeque};
use std::ops::RangeInclusive;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::{
    Requested, SortFinish, SortMode, SortPhase, SortQueue, SortSetting, SortSpawner, SortState,
    Trigger,
};

/// One recorded `start_sort`: the feature, the ids and whether the mode was `Recheck`.
type Start = (String, Vec<String>, bool);
type Ids = Arc<Mutex<HashMap<String, Vec<String>>>>;

#[derive(Default)]
struct Recorder {
    starts: Mutex<Vec<Start>>,
    stops: Mutex<Vec<String>>,
    changed: Mutex<Vec<String>>,
    finishes: Mutex<VecDeque<SortFinish>>,
    live: Mutex<usize>,
    overlaps: Mutex<usize>,
}

impl SortSpawner for Recorder {
    fn start_sort(&self, feature: &str, ids: &[String], mode: SortMode) -> anyhow::Result<String> {
        let mut live = self.live.lock().unwrap();
        if *live > 0 {
            *self.overlaps.lock().unwrap() += 1;
        }
        *live += 1;
        let recheck = matches!(mode, SortMode::Recheck);
        let mut starts = self.starts.lock().unwrap();
        starts.push((feature.to_owned(), ids.to_vec(), recheck));
        Ok(format!("s-{}", starts.len()))
    }

    fn stop(&self, session: &str) {
        self.stops.lock().unwrap().push(session.to_owned());
    }

    fn finish(&self, _session: &str) -> SortFinish {
        let mut live = self.live.lock().unwrap();
        *live = live.saturating_sub(1);
        let scripted = self.finishes.lock().unwrap().pop_front();
        scripted.unwrap_or(SortFinish::NoResult)
    }

    fn changed(&self, feature: &str) {
        self.changed.lock().unwrap().push(feature.to_owned());
    }
}

struct Env {
    rec: Arc<Recorder>,
    unsorted: Ids,
    recheck: Ids,
    now: Arc<Mutex<Instant>>,
    queue: SortQueue,
}

impl Env {
    fn new(setting: &'static str) -> Env {
        let rec = Arc::new(Recorder::default());
        let (unsorted, recheck) = (Ids::default(), Ids::default());
        let now = Arc::new(Mutex::new(Instant::now()));
        let spawner: Arc<dyn SortSpawner> = rec.clone();
        let (u, r, n) = (unsorted.clone(), recheck.clone(), now.clone());
        let queue = SortQueue::new(
            spawner,
            Box::new(move || match setting {
                "auto" => SortSetting::Auto,
                "manual" => SortSetting::Manual,
                _ => SortSetting::Off,
            }),
            Box::new(move |feature: &str| lookup(&u, feature)),
            Box::new(move |feature: &str| lookup(&r, feature)),
            Box::new(move || *n.lock().unwrap()),
        );
        Env {
            rec,
            unsorted,
            recheck,
            now,
            queue,
        }
    }

    fn set_unsorted(&self, feature: &str, ids: Vec<String>) {
        self.unsorted
            .lock()
            .unwrap()
            .insert(feature.to_owned(), ids);
    }

    fn set_recheck(&self, feature: &str, ids: Vec<String>) {
        self.recheck.lock().unwrap().insert(feature.to_owned(), ids);
    }

    fn request(&self, feature: &str, trigger: Trigger) -> String {
        requested(&self.queue.request(feature, trigger))
    }

    /// The session ends as the bridge reports it: the queue hears the end, then the free slot.
    fn end(&self, session: &str, finish: SortFinish) {
        self.rec.finishes.lock().unwrap().push_back(finish);
        self.queue.session_ended(session);
        self.queue.background_slot_freed();
    }

    fn starts(&self) -> Vec<Start> {
        self.rec.starts.lock().unwrap().clone()
    }

    fn features(&self) -> Vec<String> {
        self.starts()
            .into_iter()
            .map(|(feature, _, _)| feature)
            .collect()
    }

    fn changed(&self, feature: &str) -> usize {
        let changed = self.rec.changed.lock().unwrap();
        changed.iter().filter(|name| *name == feature).count()
    }

    fn state(&self, feature: &str) -> (&'static str, Option<String>) {
        let SortState { state, detail, .. } = self.queue.state(feature);
        (phase(&state), detail)
    }

    fn advance(&self, by: Duration) {
        let mut now = self.now.lock().unwrap();
        *now += by;
    }
}

fn lookup(ids: &Ids, feature: &str) -> Vec<String> {
    ids.lock()
        .unwrap()
        .get(feature)
        .cloned()
        .unwrap_or_default()
}

fn ids(range: RangeInclusive<usize>) -> Vec<String> {
    range.map(|n| format!("F-{n}")).collect()
}

fn requested(answer: &Requested) -> String {
    match answer {
        Requested::Started => "started".into(),
        Requested::Queued => "queued".into(),
        Requested::Ignored => "ignored".into(),
        Requested::Refused(why) => format!("refused: {why}"),
    }
}

fn phase(phase: &SortPhase) -> &'static str {
    match phase {
        SortPhase::Idle => "idle",
        SortPhase::Queued => "queued",
        SortPhase::Running => "running",
        SortPhase::Failed => "failed",
        SortPhase::Off => "off",
        SortPhase::Manual => "manual",
    }
}

fn applied(applied: usize, refused: usize) -> SortFinish {
    SortFinish::Applied { applied, refused }
}

fn auto_runs_one_feature_at_a_time() {
    let env = Env::new("auto");
    env.set_unsorted("alpha", ids(1..=2));
    env.set_unsorted("beta", ids(1..=1));

    assert_eq!(env.request("alpha", Trigger::TraceLoad), "started");
    env.request("alpha", Trigger::TraceLoad);
    assert_eq!(env.request("beta", Trigger::TraceLoad), "queued");
    assert_eq!(env.features(), ["alpha"], "one sort at a time, alpha once");

    env.set_unsorted("alpha", Vec::new());
    env.end("s-1", applied(2, 0));
    assert_eq!(
        env.features(),
        ["alpha", "beta"],
        "beta follows alpha's end"
    );

    env.set_unsorted("beta", Vec::new());
    env.end("s-2", applied(1, 0));
    assert_eq!(env.features(), ["alpha", "beta"], "nothing left to sort");
    assert_eq!(
        *env.rec.overlaps.lock().unwrap(),
        0,
        "two sorts ran at once"
    );
}

fn manual_and_off_settings() {
    let manual = Env::new("manual");
    manual.set_unsorted("alpha", ids(1..=1));
    assert_eq!(manual.request("alpha", Trigger::TraceLoad), "ignored");
    assert!(
        manual.features().is_empty(),
        "manual: a page load started a sort"
    );
    assert_eq!(manual.request("alpha", Trigger::SortNow), "started");
    assert_eq!(manual.features(), ["alpha"]);

    let off = Env::new("off");
    off.set_unsorted("alpha", ids(1..=1));
    off.set_recheck("alpha", ids(1..=1));
    off.request("alpha", Trigger::TraceLoad);
    let refused = off.request("alpha", Trigger::SortNow);
    assert!(
        refused.starts_with("refused: ") && refused.contains("plan.findings_sort"),
        "off: Sort now must be refused naming the setting, got {refused}"
    );
    off.request("alpha", Trigger::PlanDone);
    off.queue.background_slot_freed();
    off.queue.tick();
    assert!(off.features().is_empty(), "off: a sort started");
}

fn plan_done_rechecks() {
    let env = Env::new("auto");
    env.set_recheck("alpha", ids(1..=2));
    assert_eq!(env.request("alpha", Trigger::PlanDone), "started");
    assert_eq!(env.starts(), [("alpha".to_owned(), ids(1..=2), true)]);

    let empty = Env::new("auto");
    empty.request("alpha", Trigger::PlanDone);
    empty.queue.background_slot_freed();
    assert!(
        empty.features().is_empty(),
        "nothing to recheck, nothing starts"
    );
}

#[test]
fn sort_queue_honours_the_setting_and_runs_one_sort_at_a_time() {
    auto_runs_one_feature_at_a_time();
    manual_and_off_settings();
    plan_done_rechecks();
}

#[test]
fn a_failed_sort_is_not_retried_by_a_page_load_and_a_hung_sort_times_out() {
    let env = Env::new("auto");
    env.set_unsorted("alpha", ids(1..=1));
    assert_eq!(env.request("alpha", Trigger::TraceLoad), "started");
    env.end("s-1", SortFinish::NoResult);
    let failed = ("failed", Some("ended without a result".to_owned()));
    assert_eq!(env.state("alpha"), failed);

    assert_eq!(env.request("alpha", Trigger::TraceLoad), "ignored");
    assert_eq!(env.starts().len(), 1, "a page load retried the failed set");

    assert_eq!(env.request("alpha", Trigger::SortNow), "started");
    assert_eq!(env.starts().len(), 2);
    env.end("s-2", SortFinish::NoResult);
    assert_eq!(env.state("alpha"), failed);

    env.set_unsorted("alpha", vec!["F-1".into(), "F-3".into()]);
    assert_eq!(env.request("alpha", Trigger::TraceLoad), "started");
    assert_eq!(env.starts().len(), 3, "a new unsorted id starts a sort");

    env.advance(Duration::from_secs(19 * 60));
    env.queue.tick();
    assert!(env.rec.stops.lock().unwrap().is_empty(), "stopped early");
    env.advance(Duration::from_secs(60));
    env.queue.tick();
    assert_eq!(*env.rec.stops.lock().unwrap(), ["s-3"]);
    let timed_out = ("failed", Some("the sort timed out".to_owned()));
    assert_eq!(env.state("alpha"), timed_out);
}

fn a_queued_feature_is_announced() {
    let env = Env::new("auto");
    env.set_unsorted("alpha", ids(1..=1));
    env.set_unsorted("beta", ids(1..=1));
    env.request("alpha", Trigger::TraceLoad);
    assert_eq!(env.request("beta", Trigger::TraceLoad), "queued");
    assert_eq!(env.state("beta").0, "queued");
    assert!(
        env.changed("beta") >= 1,
        "beta's queued state was not announced"
    );
}

#[test]
fn a_sort_run_covers_every_batch_and_never_resends_a_refused_id() {
    a_queued_feature_is_announced();
    let env = Env::new("auto");
    env.set_unsorted("alpha", ids(1..=41));
    assert_eq!(env.request("alpha", Trigger::TraceLoad), "started");
    assert_eq!(env.starts()[0], ("alpha".to_owned(), ids(1..=40), false));
    let running = env.changed("alpha");
    assert!(running >= 1, "the running state was not announced");

    env.set_unsorted("alpha", vec!["F-7".into(), "F-41".into()]);
    env.end("s-1", applied(39, 1));
    assert_eq!(env.starts().len(), 2, "the run stopped after 40 ids");
    assert_eq!(env.starts()[1], ("alpha".to_owned(), ids(41..=41), false));

    env.set_unsorted("alpha", vec!["F-7".into()]);
    let before_end = env.changed("alpha");
    env.end("s-2", applied(1, 0));
    assert_eq!(env.starts().len(), 2, "the refused id was resent");
    let refused = ("failed", Some("1 decision was refused".to_owned()));
    assert_eq!(env.state("alpha"), refused);
    assert!(
        env.changed("alpha") > before_end,
        "the run's end was not announced"
    );
    assert_eq!(env.request("alpha", Trigger::TraceLoad), "ignored");
    assert_eq!(env.starts().len(), 2, "a page load retried the refused set");

    env.set_recheck("alpha", ids(1..=45));
    assert_eq!(env.request("alpha", Trigger::PlanDone), "started");
    assert_eq!(env.starts()[2], ("alpha".to_owned(), ids(1..=40), true));
    env.end("s-3", applied(40, 0));
    assert_eq!(env.starts().len(), 4, "the recheck stopped after 40 ids");
    assert_eq!(env.starts()[3], ("alpha".to_owned(), ids(41..=45), true));

    env.set_unsorted("alpha", Vec::new());
    let before_end = env.changed("alpha");
    env.end("s-4", applied(5, 0));
    assert_eq!(env.state("alpha").0, "idle");
    assert!(
        env.changed("alpha") > before_end,
        "the recheck's end was not announced"
    );
}
