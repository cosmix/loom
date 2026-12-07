import { dateOf, type Day } from "@/lib/statistics/days";
import type { Bucket, Unit } from "@/lib/statistics/params";
import type { DaySpan, Filters } from "@/lib/statistics/select";

export const WEEKDAY_NAMES = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"] as const;

export const UNIT_LABELS: Readonly<Record<Unit, string>> = {
  tokens: "Fresh tokens",
  weighted: "Weighted units",
  cost: "Cost at your rates",
};

const DAY_MONTH = new Intl.DateTimeFormat(undefined, { day: "numeric", month: "short" });
const DAY_MONTH_YEAR = new Intl.DateTimeFormat(undefined, {
  day: "numeric",
  month: "short",
  year: "numeric",
});
const WEEKDAY_DAY_MONTH = new Intl.DateTimeFormat(undefined, {
  weekday: "short",
  day: "numeric",
  month: "short",
});
const MONTH_YEAR = new Intl.DateTimeFormat(undefined, { month: "short", year: "numeric" });

/// "1 plan", "2 plans".
export function plural(count: number, noun: string): string {
  return `${count} ${noun}${count === 1 ? "" : "s"}`;
}

/// "5 Nov".
export function dayLabel(date: Date): string {
  return DAY_MONTH.format(date);
}

/// "09:00".
export function hourName(hour: number): string {
  return `${String(hour % 24).padStart(2, "0")}:00`;
}

/// "5 Nov – 4 Dec", one day alone, years named when the span crosses one.
export function spanText({ from, to }: DaySpan): string {
  const first = dateOf(from);
  const last = dateOf(to);
  const format = first.getFullYear() === last.getFullYear() ? DAY_MONTH : DAY_MONTH_YEAR;
  return from === to ? format.format(first) : `${format.format(first)} – ${format.format(last)}`;
}

/// Each run of set flags, named by `text`, joined by commas.
export function runsText(
  set: readonly boolean[],
  text: (first: number, last: number) => string,
): string {
  const out: string[] = [];
  let start: number | null = null;
  for (let i = 0; i <= set.length; i++) {
    if (i < set.length && set[i]) {
      start ??= i;
    } else if (start !== null) {
      out.push(text(start, i - 1));
      start = null;
    }
  }
  return out.join(", ");
}

/// "5 Nov – 4 Dec · Mon–Fri · 09:00–18:00".
export function selectionLabel(span: DaySpan, filters: Filters): string {
  const weekdays = filters.weekdays.every(Boolean)
    ? "every weekday"
    : runsText(filters.weekdays, (a, b) =>
        a === b ? WEEKDAY_NAMES[a] : `${WEEKDAY_NAMES[a]}–${WEEKDAY_NAMES[b]}`,
      );
  const hours = filters.hours.every(Boolean)
    ? "all day"
    : runsText(filters.hours, (a, b) => `${hourName(a)}–${hourName(b + 1)}`);
  return `${spanText(span)} · ${weekdays} · ${hours}`;
}

export function bucketLabel(bucket: Bucket, first: Day, last: Day): string {
  if (bucket === "month") return MONTH_YEAR.format(dateOf(first));
  if (bucket === "day") return WEEKDAY_DAY_MONTH.format(dateOf(first));
  return spanText({ from: first, to: last });
}
