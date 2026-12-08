import type { TokenUsage } from "@/api/schema";
import type { GlobalStats } from "@/api/statistics";
import {
  modelBreakdown,
  modelTotals,
  phaseRecord,
  phaseRows,
  planRows,
  projectRows,
  unpricedModels,
} from "@/lib/statistics/breakdown";
import { bucketRows } from "@/lib/statistics/buckets";
import { concurrencyOf, type Concurrency } from "@/lib/statistics/concurrency";
import { dailyTotals } from "@/lib/statistics/daily";
import { dateOf, dayOf } from "@/lib/statistics/days";
import { effortOf, type EffortView } from "@/lib/statistics/effort";
import { findingsOf } from "@/lib/statistics/findings";
import { heatView } from "@/lib/statistics/heat";
import { selectionLabel, UNIT_LABELS } from "@/lib/statistics/labels";
import type { Range, StatsParams, Unit } from "@/lib/statistics/params";
import { calendarView, clockProfiles, dayRows } from "@/lib/statistics/profiles";
import { planShape, type PlanShape } from "@/lib/statistics/shape";
import { stepSecsFor } from "@/lib/statistics/step";
import { quotaRows } from "@/lib/statistics/quota";
import type { RateCard } from "@/lib/statistics/rates";
import {
  eligibleSlices,
  filtersOf,
  onClock,
  previousSpan,
  resolveWindow,
  selectSlices,
  type DaySpan,
  type Filters,
  type Window,
} from "@/lib/statistics/select";
import { flatten, type Flat } from "@/lib/statistics/slices";
import { summarize, type Summary } from "@/lib/statistics/summary";
import { measurePlan } from "@/lib/statistics/tokens";
import { upkeepRows } from "@/lib/statistics/upkeep";
import { stickyModelColors } from "@/lib/model-color";

export { UNLABELLED } from "@/lib/statistics/slices";

export type Phase = "contract" | "executing" | "adjudication" | "retry" | "waiting";

/// Why a period is or is not compared with the one before it.
export type ComparisonState =
  /// The operator turned the comparison off.
  | "off"
  /// The "all" preset starts at the first activity, so nothing lies before it.
  | "all"
  /// The same number of days before the window hold no activity.
  | "empty"
  | "ready";

export interface Delta {
  current: number;
  previous: number | null;
}

export interface StatsView {
  /// Local midnights of the first and last selected day.
  window: { from: Date; to: Date; days: number; preset: Range | null };
  /// 7 and 24 flags.
  selection: { weekdays: boolean[]; hours: boolean[]; label: string };
  coverage: {
    plans: number;
    activeHours: number;
    projects: number;
    firstActive: Date | null;
    skipped: number;
    truncated: boolean;
  };
  projects: { name: string; plans: number; selected: boolean }[];
  unit: Unit;
  unitLabel: string;
  /// Models without a rate in any plan a figure can draw on, selected or not.
  unpriced: string[];
  /// `before` is the period compared with: the same number of days immediately before the
  /// window. Null when the preset is "all" or the comparison is off.
  comparison: { state: ComparisonState; before: DaySpan | null };
  kpis: {
    plans: Delta;
    agentSecs: Delta;
    activeHours: number;
    parallel: number;
    value: Delta;
    perHour: Delta;
    cacheHit: Delta;
    friction: Delta;
  };
  findings: { tag: string; lead: string; rest: string }[];
  /// Oldest first, from a Monday.
  calendar: {
    days: { date: string; weekday: number; value: number; inWindow: boolean }[];
    max: number;
  };
  /// One value per calendar day, aligned with `calendar.days`.
  series: {
    key: "value" | "agent" | "plans" | "friction" | "cacheHit";
    label: string;
    values: number[];
    max: number;
    selected: number;
  }[];
  /// 7, Monday first.
  byWeekday: { value: number; selected: boolean }[];
  /// 24.
  byHour: { value: number; selected: boolean }[];
  /// Newest first.
  days: {
    date: string;
    weekday: number;
    plans: number;
    activeHours: number;
    agentSecs: number;
    value: number;
    byModel: { model: string; value: number }[];
    cacheHit: number | null;
    friction: number | null;
    topModel: string | null;
  }[];
  buckets: {
    start: Date;
    end: Date;
    label: string;
    plans: number;
    total: number;
    byModel: { model: string; value: number }[];
  }[];
  models: {
    model: string;
    effort: string | null;
    lane: "claude" | "codex";
    /// Agents of the selected plans that ran this model, each plan counted whole: an agent
    /// cannot be split by hour, so a plan with any hour selected adds its full count.
    agents: number;
    value: number;
    /// Dollars of the selected tokens in every measure; null without a rate.
    cost: number | null;
    share: number;
    cacheHit: number | null;
    color: string;
  }[];
  kinds: Record<keyof TokenUsage, number>;
  phases: { stageType: string; secs: Record<Phase, number> }[];
  phaseTotals: Record<Phase, number>;
  heat: { cells: number[][]; max: number; peak: { day: number; hour: number } | null };
  quota: {
    provider: string;
    plan: string | null;
    points: { at: number; usedPercent: number; reset: boolean }[];
    medianPeak: number | null;
    tightWindows: number;
    latest: number | null;
  }[];
  plans: {
    id: string;
    name: string;
    project: string;
    finishedAt: Date;
    share: number;
    activeHours: number;
    agentSecs: number;
    parallel: number;
    value: number | null;
    cacheHit: number | null;
    phaseSecs: Record<Phase, number>;
  }[];
  upkeep: {
    project: string;
    byTrigger: Record<"background" | "button" | "refinement", number>;
    total: number;
  }[];
  /// Agents working at once over the selection, in steps of `stepSecsFor(window.days)`.
  /// `skipped` counts the plans the server sent without their agents series.
  concurrency: Concurrency & { skipped: number };
  /// The selection's models by effort level and (model, effort, lane).
  effort: EffortView;
  /// The selected plans' shape: stages, wall time and how far stages ran side by side.
  shape: PlanShape;
}

/// `previous` is null when there is no period to compare with.
function kpisOf(current: Summary, previous: Summary | null): StatsView["kpis"] {
  const delta = (read: (summary: Summary) => number): Delta => ({
    current: read(current),
    previous: previous ? read(previous) : null,
  });
  return {
    plans: delta((s) => s.plans.length),
    agentSecs: delta((s) => s.agentSecs),
    activeHours: current.activeHours,
    parallel: current.parallel,
    value: delta((s) => s.value),
    perHour: delta((s) => s.perHour),
    cacheHit: delta((s) => s.cacheHit),
    friction: delta((s) => s.friction),
  };
}

function coverageOf(data: GlobalStats, flat: Flat, current: Summary): StatsView["coverage"] {
  const { unreadable, oversize, unsupported } = data.skipped;
  return {
    plans: current.plans.length,
    activeHours: current.activeHours,
    projects: new Set(current.plans.map((sum) => flat.plans[sum.plan].project)).size,
    firstActive: flat.firstActive,
    skipped: unreadable + oversize + unsupported,
    truncated: data.truncated,
  };
}

/// The period before the window, and why it does or does not feed the comparison.
function compareWith(
  params: StatsParams,
  window: Window,
  holdsActivity: boolean,
): StatsView["comparison"] {
  if (!params.compare) return { state: "off", before: null };
  if (window.preset === "all") return { state: "all", before: null };
  return { state: holdsActivity ? "ready" : "empty", before: previousSpan(window) };
}

/// What every section reads: the payload's slices, the selection and the totals of
/// the chosen and the previous period.
function select(data: GlobalStats, params: StatsParams, rates: RateCard, now: Date) {
  const flat = flatten(data);
  const today = dayOf(now);
  const window = resolveWindow(params, today, flat.firstDay);
  const filters = filtersOf(params);
  const measures = flat.plans.map((plan) =>
    measurePlan(plan.models, params.lane, params.unit, rates),
  );
  const eligible = eligibleSlices(flat, filters, params);
  const chosen = selectSlices(eligible, window, filters);
  const comparable = params.compare && window.preset !== "all";
  const before = comparable ? selectSlices(eligible, previousSpan(window), filters) : [];
  const comparison = compareWith(params, window, before.length > 0);
  return {
    flat,
    today,
    window,
    filters,
    measures,
    eligible,
    chosen,
    comparison,
    current: summarize(chosen, measures),
    previous: before.length > 0 ? summarize(before, measures) : null,
  };
}

function periodOf(window: Window, filters: Filters): Pick<StatsView, "window" | "selection"> {
  const { from, to, days, preset } = window;
  return {
    window: { from: dateOf(from), to: dateOf(to), days, preset },
    selection: {
      weekdays: filters.weekdays,
      hours: filters.hours,
      label: selectionLabel(window, filters),
    },
  };
}

function concurrencyView(
  data: GlobalStats,
  picked: ReturnType<typeof select>,
  params: StatsParams,
): StatsView["concurrency"] {
  const { chosen, window, filters } = picked;
  const stepSecs = stepSecsFor(window.days);
  const working = { data, chosen, window, filters, lane: params.lane, stepSecs };
  return { ...concurrencyOf(working), skipped: data.skipped.working };
}

/// Every figure of the page for one selection, computed from one payload.
export function buildView(
  data: GlobalStats,
  params: StatsParams,
  rates: RateCard,
  now: Date,
): StatsView {
  const picked = select(data, params, rates, now);
  const { flat, today, window, filters, measures, eligible, chosen, current } = picked;
  const clocked = eligible.filter((slice) => onClock(slice, filters));
  const totals = dailyTotals(clocked, measures);
  const unitLabel = UNIT_LABELS[params.unit];
  const colors = stickyModelColors(flat.modelIds);
  const mix = modelBreakdown(current, measures, colors, rates);
  const order = modelTotals(mix.models).map((row) => row.model);
  const view: Omit<StatsView, "findings"> = {
    ...periodOf(window, filters),
    coverage: coverageOf(data, flat, current),
    projects: projectRows(flat, window, filters),
    unit: params.unit,
    unitLabel,
    ...mix,
    unpriced: unpricedModels(eligible, measures),
    comparison: picked.comparison,
    kpis: kpisOf(current, picked.previous),
    ...calendarView(totals, window, today, current, unitLabel),
    ...clockProfiles(eligible, window, filters, measures),
    days: dayRows(totals, window, filters, order),
    buckets: bucketRows(totals, window, params.bucket, order),
    phases: phaseRows(chosen),
    phaseTotals: phaseRecord(current.phases),
    heat: heatView(eligible, window, filters),
    quota: quotaRows(data.quota, window),
    plans: planRows(current, flat, measures),
    upkeep: upkeepRows(data.upkeep, window, filters),
    concurrency: concurrencyView(data, picked, params),
    effort: effortOf(current, measures),
    shape: planShape(
      flat,
      current.plans.map((sum) => sum.plan),
    ),
  };
  return { ...view, findings: findingsOf(view) };
}
