import { dayLabel } from "@/lib/statistics/labels";
import type { StatsView } from "@/lib/statistics/view";

export interface Tick {
  /// Seconds since the epoch.
  at: number;
  label: string;
}

/// More than this many labels along the axis would touch at the narrowest chart.
const MAX_TICKS = 7;
const DAY_STEPS = [1, 2, 7, 14];
const MONTH_STEPS = [1, 2, 3, 6, 12, 24, 60];
/// Past this many days the axis counts months, not days.
const MONTH_AXIS_DAYS = 98;
const MONTH = new Intl.DateTimeFormat(undefined, { month: "short" });
const MONTH_YEAR = new Intl.DateTimeFormat(undefined, { month: "short", year: "numeric" });

/// Seconds since the epoch of the first selected day's start and the last one's end.
export function domain(window: StatsView["window"]): [number, number] {
  const end = new Date(window.to);
  end.setDate(end.getDate() + 1);
  return [window.from.getTime() / 1000, end.getTime() / 1000];
}

/// Where `at` falls in the domain, from 0 to 1.
export function share(at: number, [start, end]: [number, number]): number {
  return Math.min(1, Math.max(0, (at - start) / Math.max(1, end - start)));
}

function dayTicks(window: StatsView["window"], [start, end]: [number, number]): Tick[] {
  const step =
    DAY_STEPS.find((days) => Math.ceil(window.days / days) <= MAX_TICKS) ??
    DAY_STEPS[DAY_STEPS.length - 1];
  const out: Tick[] = [];
  for (let day = 0; ; day += step) {
    const date = new Date(
      window.from.getFullYear(),
      window.from.getMonth(),
      window.from.getDate() + day,
    );
    if (date.getTime() / 1000 >= end) return out;
    out.push({ at: Math.max(start, date.getTime() / 1000), label: dayLabel(date) });
  }
}

/// Ticks at the first of a month; the year is named on the first tick and on each January.
function monthTicks(window: StatsView["window"], [start, end]: [number, number]): Tick[] {
  const months = window.days / 30;
  const step =
    MONTH_STEPS.find((count) => Math.ceil(months / count) <= MAX_TICKS) ??
    MONTH_STEPS[MONTH_STEPS.length - 1];
  const out: Tick[] = [];
  let date = new Date(window.from.getFullYear(), window.from.getMonth(), 1);
  if (date.getTime() / 1000 < start) date = new Date(date.getFullYear(), date.getMonth() + 1, 1);
  for (
    ;
    date.getTime() / 1000 < end;
    date = new Date(date.getFullYear(), date.getMonth() + step, 1)
  ) {
    const named = out.length === 0 || date.getMonth() === 0 ? MONTH_YEAR : MONTH;
    out.push({ at: date.getTime() / 1000, label: named.format(date) });
  }
  return out;
}

/// Axis labels for a window of 7 days up to years: days for a few weeks, weeks and fortnights
/// for a quarter, months beyond.
export function ticks(window: StatsView["window"]): Tick[] {
  const span = domain(window);
  return window.days > MONTH_AXIS_DAYS ? monthTicks(window, span) : dayTicks(window, span);
}

/// The index of the reading closest in time to the point `fraction` of the way along the domain.
export function nearestIndex(
  points: readonly { at: number }[],
  fraction: number,
  [start, end]: [number, number],
): number {
  const target = start + fraction * (end - start);
  let best = 0;
  points.forEach((point, index) => {
    if (Math.abs(point.at - target) < Math.abs(points[best].at - target)) best = index;
  });
  return best;
}
