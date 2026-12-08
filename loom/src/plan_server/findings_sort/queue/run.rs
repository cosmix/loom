//! The queue's state and its transitions. A feature's phase is derived from where it sits
//! (running, queued, failed), so no stored phase can disagree with the queue.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::time::Duration;

use super::parts::{hash_of, is_busy, refused_text, Entry, Hooks, Run, Running};
use super::{Requested, SortFinish, SortPhase, SortSetting, Trigger};
use crate::plan_server::findings_sort::SortMode;
use crate::plan_server::lifecycle::{line, safe};

/// A sort still running after this long is ended.
const TIME_LIMIT: Duration = Duration::from_secs(20 * 60);

const OFF: &str = "sorting is off in settings (plan.findings_sort)";
pub(super) const UNREADABLE_SETTING: &str = "the setting plan.findings_sort could not be read";
const NO_SESSION: &str = "no session could start";
const NO_RESULT: &str = "ended without a result";
const UNREADABLE: &str = "the result could not be read";
const UNAPPLIED: &str = "the result could not be written to the ledger";
const NOTHING_DECIDED: &str = "the sort decided nothing";
const TIMED_OUT: &str = "the sort timed out";
const LATE: &str = "the sort timed out; its late result was applied";

/// The tracked phase and detail of every feature that has one.
pub(super) type Views = BTreeMap<String, (SortPhase, Option<String>)>;

pub(super) struct State {
    queued: VecDeque<Entry>,
    running: Option<Running>,
    /// Sessions ended by the time limit or a shutdown whose end has not been heard yet, each
    /// with its feature.
    abandoned: HashMap<String, String>,
    /// Why each feature's last run failed.
    failed: HashMap<String, String>,
    /// The hash of each feature's unsorted ids when its last run failed: a page load does not
    /// retry that set.
    latched: HashMap<String, u64>,
    /// Features whose run ended since the last announcement, whatever their phase reads now.
    ended: BTreeSet<String>,
    accepting: bool,
}

impl State {
    pub fn new() -> Self {
        Self {
            queued: VecDeque::new(),
            running: None,
            abandoned: HashMap::new(),
            failed: HashMap::new(),
            latched: HashMap::new(),
            ended: BTreeSet::new(),
            accepting: true,
        }
    }

    pub fn tracked(&self, feature: &str) -> Option<(SortPhase, Option<String>)> {
        if self.is_running(feature) {
            Some((SortPhase::Running, None))
        } else if self.is_queued(feature) {
            Some((SortPhase::Queued, None))
        } else {
            let detail = self.failed.get(feature)?;
            Some((SortPhase::Failed, Some(detail.clone())))
        }
    }

    pub fn views(&self) -> Views {
        let running = self.running.iter().map(|running| &running.feature);
        let queued = self.queued.iter().map(|entry| &entry.feature);
        running
            .chain(queued)
            .chain(self.failed.keys())
            .filter_map(|feature| Some((feature.clone(), self.tracked(feature)?)))
            .collect()
    }

    /// The features to announce: a changed phase or detail since `before`, or an ended run.
    pub fn changed_since(&mut self, before: &Views) -> BTreeSet<String> {
        let after = self.views();
        let mut changed = std::mem::take(&mut self.ended);
        changed.extend(
            before
                .keys()
                .chain(after.keys())
                .filter(|feature| before.get(*feature) != after.get(*feature))
                .cloned(),
        );
        changed
    }

    fn is_running(&self, feature: &str) -> bool {
        self.running
            .as_ref()
            .is_some_and(|running| running.feature == feature)
    }

    fn is_queued(&self, feature: &str) -> bool {
        self.queued.iter().any(|entry| entry.feature == feature)
    }

    /// Whether a sort of the feature's unsorted entries runs or waits. A recheck is not one: it
    /// does not group entries no sort has read.
    fn has_unsorted_run(&self, feature: &str) -> bool {
        let running = self.running.iter().map(|r| (&r.feature, r.run.mode));
        let waiting = self.queued.iter().map(|e| (&e.feature, e.mode));
        running
            .chain(waiting)
            .any(|(name, mode)| name == feature && mode == SortMode::Unsorted)
    }

    pub fn request(&mut self, hooks: &Hooks, feature: &str, trigger: Trigger) -> Requested {
        if !self.accepting {
            return Requested::Ignored;
        }
        match trigger {
            Trigger::TraceLoad => self.trace_load(hooks, feature),
            Trigger::SortNow => self.sort_now(hooks, feature),
            Trigger::PlanDone => self.plan_done(hooks, feature),
        }
    }

    fn trace_load(&mut self, hooks: &Hooks, feature: &str) -> Requested {
        if (hooks.setting)() != SortSetting::Auto
            || self.is_running(feature)
            || self.is_queued(feature)
        {
            return Requested::Ignored;
        }
        let ids = (hooks.unsorted)(feature);
        if ids.is_empty() || self.latched.get(feature) == Some(&hash_of(ids)) {
            return Requested::Ignored;
        }
        self.enqueue(hooks, feature, SortMode::Unsorted)
    }

    fn sort_now(&mut self, hooks: &Hooks, feature: &str) -> Requested {
        match (hooks.setting)() {
            SortSetting::Off => return Requested::Refused(OFF.to_owned()),
            SortSetting::Unreadable => return Requested::Refused(UNREADABLE_SETTING.to_owned()),
            SortSetting::Auto | SortSetting::Manual => {}
        }
        self.latched.remove(feature);
        if self.has_unsorted_run(feature) || (hooks.unsorted)(feature).is_empty() {
            return Requested::Ignored;
        }
        self.enqueue(hooks, feature, SortMode::Unsorted)
    }

    fn plan_done(&mut self, hooks: &Hooks, feature: &str) -> Requested {
        if (hooks.setting)().is_off() || (hooks.recheck)(feature).is_empty() {
            return Requested::Ignored;
        }
        let waiting = |e: &Entry| e.feature == feature && e.mode == SortMode::Recheck;
        // A waiting sort of the unsorted entries keeps its place; the recheck goes behind it.
        let Some(first) = self.queued.iter().position(waiting) else {
            return self.enqueue(hooks, feature, SortMode::Recheck);
        };
        // One waiting recheck serves every finished plan: it takes a fresh snapshot.
        self.queued[first].run = None;
        let mut kept = false;
        self.queued
            .retain(|e| !waiting(e) || !std::mem::replace(&mut kept, true));
        Requested::Queued
    }

    fn enqueue(&mut self, hooks: &Hooks, feature: &str, mode: SortMode) -> Requested {
        self.failed.remove(feature);
        self.queued.push_back(Entry {
            feature: feature.to_owned(),
            mode,
            run: None,
        });
        self.drain(hooks);
        if self.is_queued(feature) {
            Requested::Queued
        } else if self.is_running(feature) {
            Requested::Started
        } else if self.failed.contains_key(feature) {
            Requested::Refused(NO_SESSION.to_owned())
        } else {
            Requested::Ignored
        }
    }

    /// Starts waiting sorts until one runs, the slot is busy or none waits.
    pub fn drain(&mut self, hooks: &Hooks) {
        while self.accepting && self.running.is_none() {
            let Some(entry) = self.queued.pop_front() else {
                return;
            };
            if !self.start(hooks, entry) {
                return;
            }
        }
    }

    /// Starts the entry's next session. False when the slot is busy and the entry waits.
    fn start(&mut self, hooks: &Hooks, entry: Entry) -> bool {
        if (hooks.setting)().is_off() {
            return true;
        }
        let Entry { feature, mode, run } = entry;
        let mut run = run.unwrap_or_else(|| Run::new(hooks, &feature, mode));
        let batch = run.next_batch();
        if batch.is_empty() {
            self.end_exhausted(hooks, &feature, &run);
            return true;
        }
        match hooks.spawner.start_sort(&feature, &batch, run.mode) {
            Ok(session) => {
                run.sent.extend(batch);
                self.failed.remove(&feature);
                self.running = Some(Running {
                    session,
                    feature,
                    started: (hooks.clock)(),
                    run,
                });
            }
            Err(error) if is_busy(&error) => {
                let run = (!run.sent.is_empty()).then_some(run);
                self.queued.push_front(Entry { feature, mode, run });
                return false;
            }
            Err(error) => {
                line(&format!(
                    "findings sort of {} could not start: {}",
                    safe(&feature),
                    safe(&format!("{error:#}"))
                ));
                self.fail(hooks, &feature, run.mode, NO_SESSION.to_owned());
                self.ended.insert(feature);
            }
        }
        true
    }

    /// `failure` is the page's text for a session that failed, used when it left no result.
    pub fn session_ended(&mut self, hooks: &Hooks, session: &str, failure: Option<&str>) {
        if let Some(feature) = self.abandoned.remove(session) {
            let outcome = hooks.spawner.finish(session);
            line(&format!(
                "an abandoned findings sort ended: {}",
                safe(&format!("{outcome:?}"))
            ));
            if matches!(outcome, SortFinish::Applied { applied: 1.., .. }) {
                self.late_result(hooks, &feature);
            }
            return;
        }
        let Some(running) = self.running.take_if(|r| r.session == session) else {
            return;
        };
        let Running { feature, run, .. } = running;
        let outcome = hooks.spawner.finish(session);
        let no_result = failure.unwrap_or(NO_RESULT);
        self.settle(hooks, feature, run, outcome, no_result);
        self.drain(hooks);
    }

    /// A sort the time limit ended still had its result applied: its failure no longer says it
    /// timed out with nothing done, and the page rereads the ledger.
    fn late_result(&mut self, hooks: &Hooks, feature: &str) {
        if self.failed.get(feature).map(String::as_str) == Some(TIMED_OUT) {
            if (hooks.unsorted)(feature).is_empty() {
                self.failed.remove(feature);
                self.latched.remove(feature);
            } else {
                self.failed.insert(feature.to_owned(), LATE.to_owned());
            }
        }
        self.ended.insert(feature.to_owned());
    }

    /// Decides what an ended session means for its run: the next batch, or the run's end.
    /// `no_result` is the failure a session that left no result reads as.
    fn settle(
        &mut self,
        hooks: &Hooks,
        feature: String,
        mut run: Run,
        outcome: SortFinish,
        no_result: &str,
    ) {
        match outcome {
            SortFinish::NoResult => self.fail(hooks, &feature, run.mode, no_result.to_owned()),
            SortFinish::Malformed(why) => {
                log_unapplied(&feature, "left an unreadable result", &why);
                self.fail(hooks, &feature, run.mode, UNREADABLE.to_owned());
            }
            SortFinish::Unapplied(why) => {
                log_unapplied(&feature, "could not write its result", &why);
                self.fail(hooks, &feature, run.mode, UNAPPLIED.to_owned());
            }
            SortFinish::Applied {
                applied: 0,
                refused,
            } => {
                let detail = match run.refused + refused {
                    0 => NOTHING_DECIDED.to_owned(),
                    total => refused_text(total),
                };
                self.fail(hooks, &feature, run.mode, detail);
            }
            SortFinish::Applied { refused, .. } => {
                run.refused += refused;
                if !run.next_batch().is_empty() {
                    let mode = run.mode;
                    let run = Some(run);
                    self.queued.push_front(Entry { feature, mode, run });
                    return;
                }
                self.end_exhausted(hooks, &feature, &run);
            }
        }
        self.ended.insert(feature);
    }

    /// The run sent its whole snapshot.
    fn end_exhausted(&mut self, hooks: &Hooks, feature: &str, run: &Run) {
        let left = (hooks.unsorted)(feature);
        if run.refused > 0 && !left.is_empty() {
            self.fail(hooks, feature, run.mode, refused_text(run.refused));
        } else {
            self.failed.remove(feature);
            // Ids a sort left unsorted are not retried by a page load until the set changes,
            // so a session that keeps omitting entries is never restarted in a loop.
            if left.is_empty() {
                self.latched.remove(feature);
            } else {
                self.latch(feature, run.mode, left);
            }
        }
        self.ended.insert(feature.to_owned());
    }

    fn fail(&mut self, hooks: &Hooks, feature: &str, mode: SortMode, detail: String) {
        self.latch(feature, mode, (hooks.unsorted)(feature));
        self.failed.insert(feature.to_owned(), detail);
    }

    /// Keeps a page load from retrying `unsorted`. A recheck never latches: it leaves unsorted
    /// entries unsorted, so no sort has had its turn at them.
    fn latch(&mut self, feature: &str, mode: SortMode, unsorted: Vec<String>) {
        if mode == SortMode::Unsorted {
            self.latched.insert(feature.to_owned(), hash_of(unsorted));
        }
    }

    /// Ends an overdue sort, then starts a waiting one: a start refused as busy is not always
    /// followed by a session end that would retry it (recovery, a session that never launched).
    pub fn tick(&mut self, hooks: &Hooks) {
        self.end_overdue(hooks);
        self.drain(hooks);
    }

    fn end_overdue(&mut self, hooks: &Hooks) {
        let now = (hooks.clock)();
        let overdue = |r: &mut Running| now.saturating_duration_since(r.started) >= TIME_LIMIT;
        let Some(running) = self.running.take_if(overdue) else {
            return;
        };
        hooks.spawner.stop(&running.session);
        let feature = running.feature.clone();
        self.abandoned.insert(running.session, feature);
        let mode = running.run.mode;
        self.fail(hooks, &running.feature, mode, TIMED_OUT.to_owned());
        self.ended.insert(running.feature);
    }

    pub fn shutdown(&mut self, hooks: &Hooks) {
        self.accepting = false;
        self.queued.clear();
        if let Some(running) = self.running.take() {
            hooks.spawner.stop(&running.session);
            self.abandoned.insert(running.session, running.feature);
        }
    }
}

/// Logs a result that was not applied; the page shows only the kind of failure.
fn log_unapplied(feature: &str, what: &str, why: &str) {
    line(&format!(
        "findings sort of {} {what}: {}",
        safe(feature),
        safe(why)
    ));
}
