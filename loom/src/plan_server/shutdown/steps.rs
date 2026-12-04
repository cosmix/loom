use std::sync::{Arc, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use super::{
    report_line, run_abort, spawn_drain, spawn_thread, DrainWait, Inner, Report, Shutdown,
    ShutdownHook, ShutdownStep, Slot, Spawn,
};

impl Shutdown {
    /// Queue the hook until its step opens. Registrations for an open or finished
    /// step drain immediately. The join waits only until the original step deadline,
    /// even if the hook registers after that deadline. After an abort, only its abort runs.
    pub fn register_step(&self, step: ShutdownStep, hook: ShutdownHook) {
        let mut state = self.inner.lock();
        if state.aborted {
            drop(state);
            run_abort(hook.abort);
            return;
        }
        let index = state.hooks.len();
        let report = state.report.clone();
        let mut drain = Some(hook.drain);
        let immediate = if (step as usize) < state.started_steps {
            drain.take()
        } else {
            None
        };
        state.hooks.push(Slot {
            step,
            name: hook.name,
            drain,
            abort: Some(hook.abort),
            outstanding: true,
        });
        drop(state);
        if let Some(report) = report {
            report_line(&report, &format!("waiting on: {}", hook.name));
            if let Some(task) = immediate {
                spawn_drain(&self.inner, index, hook.name, task, report, spawn_thread);
            }
        }
    }

    pub(super) fn start_sequence(&self, report: Report, spawn: Spawn) -> DrainWait {
        let mut state = self.inner.lock();
        state.stopping = true;
        let inner = Arc::clone(&self.inner);
        if state.report.is_some() || state.aborted {
            return DrainWait(inner);
        }
        state.report = Some(Arc::clone(&report));
        state.sequencing = true;
        let names: Vec<_> = state.hooks.iter().map(|slot| slot.name).collect();
        drop(state);
        if !names.is_empty() {
            report_line(&report, &format!("waiting on: {}", names.join(", ")));
        }
        let budgets = self.budgets;
        thread::Builder::new()
            .name("plan-shutdown-sequence".into())
            .spawn(move || {
                for step in ShutdownStep::ORDER {
                    run_step(&inner, step, budgets[step as usize], &report, spawn);
                }
                inner.lock().sequencing = false;
                inner.changed.notify_all();
            })
            .unwrap_or_else(|error| self.spawn_failed("shutdown sequence", error));
        DrainWait(Arc::clone(&self.inner))
    }
}

fn run_step(
    inner: &Arc<Inner>,
    step: ShutdownStep,
    budget: Option<Duration>,
    report: &Report,
    spawn: Spawn,
) {
    let mut state = inner.lock();
    if state.aborted {
        return;
    }
    state.deadlines[step as usize] = budget.map(|budget| Instant::now() + budget);
    state.started_steps += 1;
    let tasks: Vec<_> = state
        .hooks
        .iter_mut()
        .enumerate()
        .filter(|(_, hook)| hook.step == step)
        .filter_map(|(i, hook)| Some((i, hook.name, hook.drain.take()?)))
        .collect();
    drop(state);
    for (index, name, task) in tasks {
        spawn_drain(inner, index, name, task, Arc::clone(report), spawn);
    }
    finish_step(inner, step, report);
}

pub(super) fn finish_step(inner: &Inner, step: ShutdownStep, report: &Report) {
    for name in wait_for_step(inner, step) {
        report_line(report, &format!("abandoned: {name} ({step:?})"));
    }
}

fn wait_for_step(inner: &Inner, step: ShutdownStep) -> Vec<&'static str> {
    let mut state = inner.lock();
    while state
        .hooks
        .iter()
        .any(|slot| slot.step == step && slot.outstanding)
    {
        state = if let Some(deadline) = state.deadlines[step as usize] {
            let time_left = deadline.saturating_duration_since(Instant::now());
            if time_left.is_zero() {
                return state
                    .hooks
                    .iter_mut()
                    .filter(|slot| slot.step == step && slot.outstanding)
                    .map(|slot| {
                        slot.outstanding = false;
                        slot.name
                    })
                    .collect();
            }
            inner
                .changed
                .wait_timeout(state, time_left)
                .unwrap_or_else(PoisonError::into_inner)
                .0
        } else {
            inner
                .changed
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner)
        };
    }
    Vec::new()
}
