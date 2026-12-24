//! Agents working per bucket: the window the flow publishes and the whole-run
//! history the checkpoint keeps for the plan statistics.
//!
//! Which buckets an agent works in is decided in `super::run_state`. A bucket
//! that is over is settled: counting it again gives the same number, unless
//! evidence read since adds to it. The open bucket is counted as of now.

use super::accumulate::{AgentState, StageAgents};
use super::model::{AgentKind, RunConcurrency, WorkingCounts, ACTIVE_BUCKETS};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Most elements one kind's history keeps: 7 days of 30 s buckets (20160) with
/// room to spare. A longer run doubles [`WorkingHistory::unit`] instead of
/// growing, so the history stays near 100 KB of checkpoint JSON per kind (at
/// most four digits and a comma per element) however long the run is.
pub const MAX_HISTORY_LEN: usize = 20_480;

/// Largest [`WorkingHistory::unit`] a loaded history may carry: 30 s times
/// [`MAX_HISTORY_LEN`] times 4096 is about 80 years, far past any run. A larger
/// unit comes from a file written by something else; it would coarsen every
/// later pass until the history holds nothing. Growth does not stop here: a run
/// that needed a larger unit would have its saved checkpoint refused, which no
/// run reaches before the span of this ceiling.
pub(super) const MAX_UNIT: i64 = 4096;

/// Whole-run counts of working agents per bucket, settled bucket by bucket as
/// the passes see them end.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkingHistory {
    /// Bucket index of element 0; meaningless while the history is empty.
    pub start: i64,
    /// Buckets one element covers: 1 until the history outgrows
    /// [`MAX_HISTORY_LEN`], then doubled each time it does again. An element
    /// holds the maximum over its buckets.
    pub unit: i64,
    /// From the first bucket with a working agent to the last; zeros between.
    pub counts: WorkingCounts,
}

impl Default for WorkingHistory {
    fn default() -> Self {
        Self {
            start: 0,
            unit: 1,
            counts: WorkingCounts::default(),
        }
    }
}

impl WorkingHistory {
    /// Whether no bucket had a working agent.
    pub fn is_empty(&self) -> bool {
        self.counts.main.is_empty()
    }

    /// Whether every consumer can use this history as it is. A checkpoint is a
    /// file anyone may have written, and a unit below 1 or above [`MAX_UNIT`],
    /// a start before the epoch, a span that overflows, columns of different
    /// lengths or more elements than [`MAX_HISTORY_LEN`] would reach the plan
    /// statistics unchecked. A start in the future cannot be refused here: the
    /// history has no clock.
    pub(super) fn is_sound(&self) -> bool {
        let len = self.counts.main.len();
        let in_bounds = (1..=MAX_UNIT).contains(&self.unit)
            && self.start >= 0
            && len <= MAX_HISTORY_LEN
            && self.counts.subagent.len() == len
            && self.counts.codex.len() == len
            && self.counts.agy.len() == len;
        in_bounds
            && i64::try_from(len)
                .ok()
                .and_then(|len| len.checked_mul(self.unit))
                .and_then(|span| self.start.checked_add(span))
                .is_some()
    }

    /// Settles every bucket before `end` that the buckets and runs `stages` hold
    /// can reach, from the oldest bucket any agent worked in: an element only ever
    /// rises to the maximum, so settling a bucket again changes nothing unless
    /// a line read since added to it. Buckets at or after `end` count for
    /// nothing. That is how usage read late (a Codex
    /// rollout found at the final scan, a lookup retried after a miss, a pass
    /// cut short) reaches buckets already behind. A pass over idle agents
    /// therefore changes nothing and the checkpoint is not rewritten for it;
    /// zeros between two active stretches come from [`Self::set`] growing the
    /// columns. Buckets further back than the history spans at its current
    /// unit are left out; the range is counted [`MAX_HISTORY_LEN`] buckets at
    /// a time so the allocation stays bounded.
    ///
    /// The caller must prune the agents' buckets only after this and
    /// [`Self::closed`]: an agent read for the first time still holds all its
    /// buckets then, and prunes only afterwards.
    pub(super) fn record(&mut self, stages: &BTreeMap<String, StageAgents>, end: i64) {
        let Some((oldest, _)) = worked_range(stages) else {
            return;
        };
        let reach = i64::try_from(MAX_HISTORY_LEN)
            .ok()
            .and_then(|len| len.checked_mul(self.unit.max(1)))
            .unwrap_or(i64::MAX);
        let first = oldest.max(end.saturating_sub(reach).max(0));
        for chunk in (first..end).step_by(MAX_HISTORY_LEN) {
            let chunk_end = end.min(chunk.saturating_add(MAX_HISTORY_LEN as i64));
            let counts = working_counts(stages, chunk, chunk_end);
            for (offset, bucket) in (chunk..chunk_end).enumerate() {
                let found = [
                    counts.main[offset],
                    counts.subagent[offset],
                    counts.codex[offset],
                    counts.agy[offset],
                ];
                if found.iter().any(|count| *count > 0) {
                    self.set(bucket, found);
                }
            }
        }
    }

    /// Include the live bucket without committing it or projecting activity into the future.
    /// On long runs a coarsened cell can already cover now. Merge it by per-kind maximum,
    /// just as set() does, so the open cell contributes only once.
    pub(super) fn concurrency(&self, now: i64, live: &WorkingCounts) -> Option<RunConcurrency> {
        let empty = WorkingCounts::default();
        let history = if now < self.start {
            &empty
        } else {
            &self.counts
        };
        let open = self.index_of(now).min(history.main.len());
        let mut peak = 0;
        let mut sum = 0_u64;
        let mut active = 0_u32;
        for i in 0..=open {
            let count = |past: &[u32], recent: &[u32]| {
                let saved = past.get(i).copied().unwrap_or_default();
                if i == open {
                    saved.max(recent.last().copied().unwrap_or_default())
                } else {
                    saved
                }
            };
            let total = count(&history.main, &live.main)
                .saturating_add(count(&history.subagent, &live.subagent))
                .saturating_add(count(&history.codex, &live.codex))
                .saturating_add(count(&history.agy, &live.agy));
            if total > 0 {
                peak = peak.max(total);
                sum += u64::from(total);
                active += 1;
            }
        }
        (active > 0).then(|| RunConcurrency {
            peak,
            mean_while_working: sum as f64 / f64::from(active),
        })
    }

    /// A copy settled through the last bucket any agent worked in and the tail
    /// after it: the history of a run that has ended. `now_bucket` caps
    /// that last bucket, so a line dated in the future (a wrong host clock, a
    /// garbled timestamp) cannot stretch the history until it coarsens; usage
    /// held after `now_bucket` is not counted ([`Self::record`] skips buckets
    /// at or after its end).
    pub(super) fn closed(&self, stages: &BTreeMap<String, StageAgents>, now_bucket: i64) -> Self {
        let mut closed = self.clone();
        if let Some((_, last)) = worked_range(stages) {
            let end = last.min(now_bucket).saturating_add(ACTIVE_BUCKETS as i64);
            closed.record(stages, end);
        }
        closed
    }

    /// Raises `bucket`'s element to `found` (main, subagent, codex, agy), growing
    /// with zeros up to it; a full history doubles its unit first. A non-zero
    /// `found` before `start` grows the history backwards instead (an agent
    /// read late, whose usage predates every bucket recorded so far).
    fn set(&mut self, bucket: i64, found: [u32; 4]) {
        if self.is_empty() {
            self.start = bucket;
        }
        if bucket < self.start
            && (found.iter().all(|count| *count == 0) || !self.extend_back(bucket))
        {
            return;
        }
        let mut index = self.index_of(bucket);
        while index >= MAX_HISTORY_LEN {
            self.halve();
            index = self.index_of(bucket);
        }
        let columns = [
            &mut self.counts.main,
            &mut self.counts.subagent,
            &mut self.counts.codex,
            &mut self.counts.agy,
        ];
        for (column, count) in columns.into_iter().zip(found) {
            if column.len() <= index {
                column.resize(index + 1, 0);
            }
            column[index] = column[index].max(count);
        }
    }

    /// Moves `start` back to the element boundary at or before `bucket`, a
    /// whole number of units before the old start so existing elements keep
    /// their alignment, and prepends zeros for the new elements. A history
    /// that would pass [`MAX_HISTORY_LEN`] doubles its unit (merging by
    /// maximum) until it fits. Whether it extended: a bucket before the epoch
    /// or a boundary that would fall before it (only with a unit above the
    /// bucket index) is not representable and is left out, with the history
    /// untouched.
    fn extend_back(&mut self, bucket: i64) -> bool {
        let Some((halvings, steps, new_start)) = self.plan_extension(bucket) else {
            return false;
        };
        self.unit = self.unit.max(1);
        for _ in 0..halvings {
            self.halve();
        }
        for column in [
            &mut self.counts.main,
            &mut self.counts.subagent,
            &mut self.counts.codex,
            &mut self.counts.agy,
        ] {
            let mut grown = vec![0; steps];
            grown.append(column);
            *column = grown;
        }
        self.start = new_start;
        true
    }

    /// How [`Self::extend_back`] reaches `bucket`: the halvings, the elements
    /// to prepend and the new start; `None` when no unit gets there. Works on
    /// copies, so a refusal changes nothing.
    fn plan_extension(&self, bucket: i64) -> Option<(usize, usize, i64)> {
        if bucket < 0 {
            return None;
        }
        let gap = self.start.saturating_sub(bucket);
        let (mut unit, mut len, mut halvings) = (self.unit.max(1), self.counts.main.len(), 0);
        loop {
            let steps = usize::try_from((gap - 1) / unit + 1).unwrap_or(usize::MAX);
            if len.saturating_add(steps) <= MAX_HISTORY_LEN {
                let span = i64::try_from(steps).ok()?.checked_mul(unit)?;
                let new_start = self.start.checked_sub(span).filter(|start| *start >= 0)?;
                return Some((halvings, steps, new_start));
            }
            unit = unit.checked_mul(2)?;
            len = len.div_ceil(2);
            halvings += 1;
        }
    }

    fn index_of(&self, bucket: i64) -> usize {
        let offset = bucket.saturating_sub(self.start);
        usize::try_from(offset / self.unit.max(1)).unwrap_or(usize::MAX)
    }

    fn halve(&mut self) {
        halve_max(&mut self.counts.main);
        halve_max(&mut self.counts.subagent);
        halve_max(&mut self.counts.codex);
        halve_max(&mut self.counts.agy);
        self.unit = self.unit.max(1).saturating_mul(2);
    }
}

/// Merges adjacent pairs of `values` into their maximum: half as many elements
/// that each cover twice the time. A busy minute is never summed into two.
pub fn halve_max(values: &mut Vec<u32>) {
    *values = values
        .chunks(2)
        .map(|pair| pair.iter().copied().max().unwrap_or(0))
        .collect();
}

/// The oldest and the newest bucket some agent used fresh tokens in or a
/// recorded run covers.
fn worked_range(stages: &BTreeMap<String, StageAgents>) -> Option<(i64, i64)> {
    let agents = stages.values().flat_map(StageAgents::values);
    agents
        .flat_map(|agent| {
            let used = agent.buckets.iter();
            used.filter(|(_, usage)| usage.fresh() > 0)
                .map(|(bucket, _)| (*bucket, *bucket))
                .chain(agent.runs.range())
        })
        .reduce(|range, next| (range.0.min(next.0), range.1.max(next.1)))
}

/// How many agents of each kind worked in each bucket of `first..end`, all of
/// them over, oldest first; empty when `end` is not past `first`.
pub(super) fn working_counts(
    stages: &BTreeMap<String, StageAgents>,
    first: i64,
    end: i64,
) -> WorkingCounts {
    settled_counts(stages.values().flat_map(StageAgents::values), first, end)
}

/// The `len` buckets up to `now_bucket`: the settled counts of the buckets that
/// are over, then how many of `agents` work now.
pub(super) fn window_counts<'a>(
    agents: impl Iterator<Item = &'a AgentState> + Clone,
    now_bucket: i64,
    len: usize,
) -> WorkingCounts {
    let first = now_bucket - (len as i64 - 1);
    let mut counts = settled_counts(agents.clone(), first, now_bucket);
    for kind in [
        AgentKind::Main,
        AgentKind::Subagent,
        AgentKind::Codex,
        AgentKind::Agy,
    ] {
        let working = agents
            .clone()
            .filter(|agent| agent.kind == kind && agent.works_now(now_bucket))
            .count();
        column(&mut counts, kind).push(u32::try_from(working).unwrap_or(u32::MAX));
    }
    counts
}

/// The agents of every kind in each bucket of `counts`.
pub(super) fn totals(counts: &WorkingCounts) -> Vec<u32> {
    let others = counts.subagent.iter().zip(&counts.codex).zip(&counts.agy);
    let all = counts.main.iter().zip(others);
    all.map(|(main, ((subagent, codex), agy))| {
        main.saturating_add(*subagent)
            .saturating_add(*codex)
            .saturating_add(*agy)
    })
    .collect()
}

fn settled_counts<'a>(
    agents: impl Iterator<Item = &'a AgentState>,
    first: i64,
    end: i64,
) -> WorkingCounts {
    let len = usize::try_from(end.saturating_sub(first)).unwrap_or(0);
    let mut counts = WorkingCounts {
        main: vec![0; len],
        subagent: vec![0; len],
        codex: vec![0; len],
        agy: vec![0; len],
    };
    if len == 0 {
        return counts;
    }
    for agent in agents {
        let stretches = agent.worked(first, end - 1);
        mark_working(&stretches, first, end, column(&mut counts, agent.kind));
    }
    counts
}

fn column(counts: &mut WorkingCounts, kind: AgentKind) -> &mut Vec<u32> {
    match kind {
        AgentKind::Main => &mut counts.main,
        AgentKind::Subagent => &mut counts.subagent,
        AgentKind::Codex => &mut counts.codex,
        AgentKind::Agy => &mut counts.agy,
    }
}

/// Adds one to `column` for every bucket of `first..end` that `stretches`,
/// sorted by first bucket, cover. A bucket counts once however many stretches
/// reach it, because `marked_to` is the last bucket already counted.
fn mark_working(stretches: &[(i64, i64)], first: i64, end: i64, column: &mut [u32]) {
    let mut marked_to = first - 1;
    for (from, to) in stretches {
        let to = (*to).min(end - 1);
        for working in (*from).max(marked_to + 1)..=to {
            let slot = &mut column[(working - first) as usize];
            *slot = slot.saturating_add(1);
        }
        marked_to = marked_to.max(to);
    }
}

#[cfg(test)]
#[path = "working_tests.rs"]
mod tests;
