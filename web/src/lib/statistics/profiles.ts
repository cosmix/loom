import { stacked, type DayTotal } from "@/lib/statistics/daily";
import { keyOf, mondayOf, weekdayOf, type Day } from "@/lib/statistics/days";
import { inSpan, type DaySpan, type Filters, type Window } from "@/lib/statistics/select";
import type { Slice } from "@/lib/statistics/slices";
import { ratio, type Summary } from "@/lib/statistics/summary";
import type { PlanMeasure } from "@/lib/statistics/tokens";
import type { StatsView } from "@/lib/statistics/view";
import { maxOf } from "@/lib/tokens";

const LOOKBACK_DAYS = 13 * 7;
const MAX_WEEKS = 53;

/// Whole weeks from the Monday on or before the earlier of the window's start and
/// thirteen weeks ago, to today; the newest 53 weeks at most.
function calendarDays(window: Window, today: Day): Day[] {
  const wanted = mondayOf(Math.min(window.from, today - LOOKBACK_DAYS));
  const first = Math.max(wanted, mondayOf(today) - (MAX_WEEKS - 1) * 7);
  return Array.from({ length: today - first + 1 }, (_, index) => first + index);
}

type Series = StatsView["series"][number];

function seriesRows(
  days: readonly (DayTotal | undefined)[],
  summary: Summary,
  unitLabel: string,
): Series[] {
  const row = (
    key: Series["key"],
    label: string,
    selected: number,
    read: (total: DayTotal) => number,
  ): Series => {
    const values = days.map((total) => (total ? read(total) : 0));
    return { key, label, values, max: maxOf(values), selected };
  };
  return [
    row("value", unitLabel, summary.value, (t) => t.value),
    row("agent", "Agent time", summary.agentSecs, (t) => t.agentSecs),
    row("plans", "Plans active", summary.plans.length, (t) => t.plans.size),
    row("friction", "Friction", summary.friction, (t) => ratio(t.frictionSecs, t.agentSecs)),
    row("cacheHit", "Cache hit", summary.cacheHit, (t) => ratio(t.cacheRead, t.cacheBase)),
  ];
}

/// The calendar and the five per-day metrics. They ignore the window, so a
/// different choice of dates is visible; `totals` already carries the weekday,
/// hour, project and lane selection.
export function calendarView(
  totals: ReadonlyMap<Day, DayTotal>,
  window: Window,
  today: Day,
  summary: Summary,
  unitLabel: string,
): Pick<StatsView, "calendar" | "series"> {
  const days = calendarDays(window, today);
  const found = days.map((day) => totals.get(day));
  const series = seriesRows(found, summary, unitLabel);
  return {
    calendar: {
      days: days.map((day, index) => ({
        date: keyOf(day),
        weekday: weekdayOf(day),
        value: found[index]?.value ?? 0,
        inWindow: inSpan(day, window),
      })),
      max: series[0].max,
    },
    series,
  };
}

/// The weekday profile ignores the weekday selection and the hour profile the hour
/// selection; both apply the window and the other of the two.
export function clockProfiles(
  slices: readonly Slice[],
  span: DaySpan,
  filters: Filters,
  measures: readonly PlanMeasure[],
): Pick<StatsView, "byWeekday" | "byHour"> {
  const weekdays = Array<number>(7).fill(0);
  const hours = Array<number>(24).fill(0);
  for (const slice of slices) {
    if (!inSpan(slice.day, span)) continue;
    const value = measures[slice.plan].value * slice.share;
    if (filters.hours[slice.hour]) weekdays[slice.weekday] += value;
    if (filters.weekdays[slice.weekday]) hours[slice.hour] += value;
  }
  return {
    byWeekday: weekdays.map((value, i) => ({ value, selected: filters.weekdays[i] })),
    byHour: hours.map((value, i) => ({ value, selected: filters.hours[i] })),
  };
}

function dayRow(
  day: Day,
  total: DayTotal | undefined,
  order: readonly string[],
): StatsView["days"][number] {
  const byModel = total ? stacked(total.byModel, order) : [];
  let top: { model: string; value: number } | null = null;
  for (const part of byModel) if (!top || part.value > top.value) top = part;
  return {
    date: keyOf(day),
    weekday: weekdayOf(day),
    plans: total?.plans.size ?? 0,
    activeHours: total?.hours.size ?? 0,
    agentSecs: total?.agentSecs ?? 0,
    value: total?.value ?? 0,
    byModel,
    cacheHit: total && total.cacheBase > 0 ? total.cacheRead / total.cacheBase : null,
    friction: total && total.agentSecs > 0 ? total.frictionSecs / total.agentSecs : null,
    topModel: top?.model ?? null,
  };
}

/// One row per day of the window whose weekday is selected, newest first.
export function dayRows(
  totals: ReadonlyMap<Day, DayTotal>,
  window: Window,
  filters: Filters,
  order: readonly string[],
): StatsView["days"] {
  const rows: StatsView["days"] = [];
  for (let day = window.to; day >= window.from; day--) {
    if (filters.weekdays[weekdayOf(day)]) rows.push(dayRow(day, totals.get(day), order));
  }
  return rows;
}
