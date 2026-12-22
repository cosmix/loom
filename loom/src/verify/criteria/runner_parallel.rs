//! The acceptance criteria of one run at the same time, their outcomes
//! released in criterion order whatever order they finish in.
//!
//! Each worker thread runs one criterion after another; a check slot, taken by
//! the executor, is what bounds the commands that run at once across jobs.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

use anyhow::{Error, Result};

use super::{run_one, CollectedResults, CriteriaConfig, RunSetting};
use crate::models::stage::{AcceptanceCriterion, Stage, StageType};
use crate::verify::criteria::slots;

/// A criterion and its 0-based index in the stage's list.
pub(super) type Selected<'a> = (usize, &'a AcceptanceCriterion);

/// Whether the `selected` criteria run at the same time. Outside a host job no
/// ceiling holds over them, so they run one after another there.
pub(super) fn runs_concurrently(
    stage: &Stage,
    config: &CriteriaConfig,
    selected: &[Selected<'_>],
) -> bool {
    config.concurrent_criteria
        && stage.stage_type == StageType::Standard
        && selected.len() > 1
        && slots::in_job()
}

/// Run the `selected` criteria at the same time; results and observer calls
/// come in the order of `selected`. The ceiling read here bounds the threads,
/// since one beyond it would only wait for a slot: a ceiling raised during the
/// run is used in full by the next one.
pub(super) fn run_concurrently(
    selected: &[Selected<'_>],
    setting: &RunSetting,
    working_dir: Option<&Path>,
    config: &CriteriaConfig,
) -> Result<CollectedResults> {
    let ceiling = slots::ceiling_now().unwrap_or(1);
    let workers = selected.len().min(ceiling).max(1);
    let mut collected = CollectedResults::default();
    run_positions(
        workers,
        selected.len(),
        |position| run_one(selected[position], setting, working_dir, config),
        |position, evaluated| {
            if let Some(observer) = &config.observer {
                observer.notify(selected[position].0, &evaluated.result);
            }
            collected.push(evaluated);
        },
    )?;
    Ok(collected)
}

/// Call `run` for the positions `0..count` from `workers` threads, each taking
/// the next one, and `release` for each success in position order, one call at
/// a time.
///
/// After an error no further position starts; those already started finish and
/// are released, and the error of the lowest position is returned.
fn run_positions<T: Send>(
    workers: usize,
    count: usize,
    run: impl Fn(usize) -> Result<T> + Sync,
    mut release: impl FnMut(usize, T) + Send,
) -> Result<()> {
    let next = AtomicUsize::new(0);
    let mut first_error: Option<Error> = None;
    let ended = Mutex::new(
        (InOrder::default(), |position, item: Result<T>| match item {
            Ok(item) => release(position, item),
            Err(error) => {
                first_error.get_or_insert(error);
            }
        }),
    );
    let work = || loop {
        let position = next.fetch_add(1, Ordering::SeqCst);
        if position >= count {
            return;
        }
        let item = run(position);
        if item.is_err() {
            // The abort flag is the counter itself, moved past the end: the
            // positions started so far stay a gapless prefix, so every one of
            // them is released.
            next.fetch_max(count, Ordering::SeqCst);
        }
        let mut ended = ended.lock().unwrap_or_else(PoisonError::into_inner);
        let (order, settle) = &mut *ended;
        for (position, item) in order.push(position, (position, item)) {
            settle(position, item);
        }
    };
    std::thread::scope(|scope| {
        for _ in 0..workers {
            slots::scoped(scope, work);
        }
    });
    drop(ended);
    first_error.map_or(Ok(()), Err)
}

/// Holds items that arrive in any order until every earlier one has arrived.
struct InOrder<T> {
    next: usize,
    waiting: BTreeMap<usize, T>,
}

impl<T> Default for InOrder<T> {
    fn default() -> Self {
        Self {
            next: 0,
            waiting: BTreeMap::new(),
        }
    }
}

impl<T> InOrder<T> {
    /// Add the item at `position`; the items this makes a complete prefix, in
    /// position order, each returned once.
    fn push(&mut self, position: usize, item: T) -> Vec<T> {
        self.waiting.insert(position, item);
        let mut released = Vec::new();
        while let Some(item) = self.waiting.remove(&self.next) {
            released.push(item);
            self.next += 1;
        }
        released
    }
}

#[cfg(test)]
#[path = "runner_parallel_tests.rs"]
mod tests;
