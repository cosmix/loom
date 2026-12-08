//! An archived record as a [`PlanDigest`]: each stage's phase spans cut at UTC hour
//! boundaries.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};

use super::wire::{PhaseSecs, PlanDigest, StageDigest, WorkingCells};
use super::working::CellBudget;
use crate::models::stage::phases::{Phase, PhaseSpan};
use crate::plan_stats::{PlanStatsRecord, StageStats};

const HOUR_SECS: i64 = 3600;

/// Hour entries one record may need, over all its stages. A year of one stage is 8784, so
/// only a planted record comes near; without a bound one span could cover millennia. Revisit
/// if a real plan's stages add up to years of phase time.
const MAX_RECORD_HOURS: usize = 20_000;
/// Hour entries one payload carries. Revisit if real archives are cut by it.
const MAX_PAYLOAD_HOURS: usize = 500_000;

type Hours = BTreeMap<i64, [i64; 5]>;

/// The start of the UTC hour holding the epoch second `secs`.
pub(super) fn hour_start(secs: i64) -> i64 {
    secs - secs.rem_euclid(HOUR_SECS)
}

/// What [`plan_digests`] keeps and leaves out.
pub(super) struct Digests {
    /// Newest first by end.
    pub(super) plans: Vec<PlanDigest>,
    /// Records left out for their hours.
    pub(super) over_hours: u32,
    /// Kept records whose working series was left out.
    pub(super) working_left_out: u32,
}

/// The digests of `records`, newest first by end. A record is left out when it is over
/// [`MAX_RECORD_HOURS`] or no longer fits what the newer ones left of [`MAX_PAYLOAD_HOURS`];
/// a kept record's working series is left out the same way under the cell budget. Neither a
/// record nor a series is ever cut.
pub(super) fn plan_digests(mut records: Vec<PlanStatsRecord>) -> Digests {
    records.sort_by(|a, b| (b.ended_at, &b.plan_id).cmp(&(a.ended_at, &a.plan_id)));
    let mut left = MAX_PAYLOAD_HOURS;
    let mut cells = CellBudget::new();
    let mut over_hours = 0_u32;
    let mut plans = Vec::with_capacity(records.len());
    for record in records {
        match record_hours(&record).filter(|needed| *needed <= left) {
            Some(needed) => {
                left -= needed;
                let working = cells.take(record.working.as_ref());
                plans.push(plan_digest(record, working));
            }
            None => over_hours = over_hours.saturating_add(1),
        }
    }
    Digests {
        plans,
        over_hours,
        working_left_out: cells.left_out,
    }
}

/// The hour entries `record` needs, counted from its span bounds without building one.
/// `None` over [`MAX_RECORD_HOURS`], or when spans lie on one another so often that cutting
/// them would take that much more work than their entries show.
fn record_hours(record: &PlanStatsRecord) -> Option<usize> {
    let (mut entries, mut pieces, mut spans) = (0_usize, 0_usize, 0_usize);
    for stage in &record.stages {
        let mut ranges: Vec<(i64, i64)> = stage
            .phases
            .iter()
            .filter_map(|span| hour_range(span, record.ended_at))
            .collect();
        ranges.sort_unstable();
        let mut next = i64::MIN;
        let mut own = 0_usize;
        for &(first, last) in &ranges {
            pieces = pieces.saturating_add(hour_count(first, last));
            if last >= next {
                own = own.saturating_add(hour_count(first.max(next), last));
                next = last + 1;
            }
        }
        spans = spans.saturating_add(ranges.len());
        // A stage without time still takes one entry.
        entries = entries.saturating_add(own.max(1));
    }
    // Spans that follow one another share at most one hour each.
    let fits = entries <= MAX_RECORD_HOURS && pieces <= MAX_RECORD_HOURS.saturating_add(spans);
    fits.then_some(entries)
}

/// The numbers of the first and last UTC hour `span` has time in; `None` without time.
fn hour_range(span: &PhaseSpan, plan_end: DateTime<Utc>) -> Option<(i64, i64)> {
    let (start, end) = bounds(span, plan_end);
    (start < end).then(|| (start.div_euclid(HOUR_SECS), (end - 1).div_euclid(HOUR_SECS)))
}

fn hour_count(first: i64, last: i64) -> usize {
    usize::try_from(last - first + 1).unwrap_or(usize::MAX)
}

/// The span's epoch seconds; a span still open ends at `plan_end`.
fn bounds(span: &PhaseSpan, plan_end: DateTime<Utc>) -> (i64, i64) {
    let end = span.ended_at.unwrap_or(plan_end);
    (span.started_at.timestamp(), end.timestamp())
}

fn plan_digest(record: PlanStatsRecord, working: Option<WorkingCells>) -> PlanDigest {
    let ended_at = record.ended_at;
    PlanDigest {
        plan_id: record.plan_id,
        plan_name: record.plan_name,
        project: record.project,
        started_at: record.started_at,
        ended_at,
        wall_secs: record.wall_secs,
        execution_secs: record.execution_secs,
        stages: record
            .stages
            .into_iter()
            .map(|stage| stage_digest(stage, ended_at))
            .collect(),
        models: record.models,
        working,
    }
}

fn stage_digest(stage: StageStats, plan_end: DateTime<Utc>) -> StageDigest {
    let hours = stage_hours(&stage.phases, plan_end);
    StageDigest {
        stage_type: stage.stage_type,
        status: stage.status,
        execution_secs: stage.execution_secs,
        tokens: stage.tokens,
        phase_secs: phase_totals(&hours),
        hours,
    }
}

/// The stage's seconds per hour and phase. A stage without time gets one empty entry at the
/// plan's last hour, so its tokens have one.
fn stage_hours(spans: &[PhaseSpan], plan_end: DateTime<Utc>) -> Vec<(i64, [i64; 5])> {
    let mut hours = Hours::new();
    for span in spans {
        add_span(&mut hours, column(span.phase), bounds(span, plan_end));
    }
    if hours.is_empty() {
        hours.insert(hour_start(plan_end.timestamp()), [0; 5]);
    }
    hours.into_iter().collect()
}

fn add_span(hours: &mut Hours, column: usize, (start, end): (i64, i64)) {
    let mut at = start;
    while at < end {
        let hour = hour_start(at);
        let next = end.min(hour + HOUR_SECS);
        hours.entry(hour).or_default()[column] += next - at;
        at = next;
    }
}

/// The phase's place in an `hours` entry.
fn column(phase: Phase) -> usize {
    match phase {
        Phase::Contract => 0,
        Phase::Executing => 1,
        Phase::Adjudication => 2,
        Phase::Retry => 3,
        Phase::Waiting => 4,
    }
}

fn phase_totals(hours: &[(i64, [i64; 5])]) -> PhaseSecs {
    let mut sums = [0_i64; 5];
    for (_, secs) in hours {
        for (sum, value) in sums.iter_mut().zip(secs) {
            *sum += value;
        }
    }
    let [contract, executing, adjudication, retry, waiting] = sums;
    PhaseSecs {
        contract,
        executing,
        adjudication,
        retry,
        waiting,
    }
}
