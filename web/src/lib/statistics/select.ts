import { dayFromKey, type Day } from "@/lib/statistics/days";
import type { Range, StatsParams } from "@/lib/statistics/params";
import type { Flat, Slice } from "@/lib/statistics/slices";
import { sumTokens } from "@/lib/tokens";

export interface DaySpan {
  from: Day;
  to: Day;
}

export interface Window extends DaySpan {
  days: number;
  /// Null when `from` and `to` are set.
  preset: Range | null;
}

/// The longest window, ten years: `from` and `to` come from the address bar and
/// every day of the window costs a row. Revisit if an archive can span longer.
const MAX_WINDOW_DAYS = 3660;

function windowOf(from: Day, to: Day, preset: Range | null): Window {
  const first = Math.max(from, to - MAX_WINDOW_DAYS + 1);
  return { from: first, to, days: to - first + 1, preset };
}

/// The chosen days: `from` to `to` when set, else the preset ending `today`.
export function resolveWindow(params: StatsParams, today: Day, firstDay: Day | null): Window {
  if (params.from !== null && params.to !== null) {
    return windowOf(dayFromKey(params.from), dayFromKey(params.to), null);
  }
  if (params.range === "all") return windowOf(Math.min(firstDay ?? today, today), today, "all");
  return windowOf(today - params.range + 1, today, params.range);
}

/// The same number of days immediately before the window.
export function previousSpan(window: Window): DaySpan {
  return { from: window.from - window.days, to: window.from - 1 };
}

/// An "empty means all" index list as one flag per index.
export function flags(list: readonly number[], size: number): boolean[] {
  if (list.length === 0) return Array<boolean>(size).fill(true);
  const out = Array<boolean>(size).fill(false);
  for (const index of list) out[index] = true;
  return out;
}

export interface Filters {
  weekdays: boolean[];
  hours: boolean[];
  /// Empty means every project.
  projects: ReadonlySet<string>;
}

export function filtersOf(params: StatsParams): Filters {
  return {
    weekdays: flags(params.weekdays, 7),
    hours: flags(params.hours, 24),
    projects: new Set(params.projects),
  };
}

export function projectChosen(filters: Filters, project: string): boolean {
  return filters.projects.size === 0 || filters.projects.has(project);
}

/// The slices of plans that pass the project and lane selection. A plan without
/// tokens in the chosen lane leaves the selection whole, its time included.
export function eligibleSlices(flat: Flat, filters: Filters, params: StatsParams): Slice[] {
  const keep = flat.plans.map(
    (plan) =>
      projectChosen(filters, plan.project) &&
      (params.lane === "all" ||
        plan.models.some((use) => use.lane === params.lane && sumTokens(use.tokens) > 0)),
  );
  return flat.slices.filter((slice) => keep[slice.plan]);
}

export function inSpan(day: Day, span: DaySpan): boolean {
  return day >= span.from && day <= span.to;
}

/// Whether the weekday and the hour of a slice are both selected.
export function onClock(slice: { weekday: number; hour: number }, filters: Filters): boolean {
  return filters.weekdays[slice.weekday] && filters.hours[slice.hour];
}

/// The selected slices of `span`.
export function selectSlices(slices: readonly Slice[], span: DaySpan, filters: Filters): Slice[] {
  return slices.filter((slice) => inSpan(slice.day, span) && onClock(slice, filters));
}
