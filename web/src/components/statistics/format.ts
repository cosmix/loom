import type { Delta, StatsView } from "@/lib/statistics/view";
import type { Unit } from "@/lib/statistics/params";
import { compactTokens } from "@/lib/tokens";

const EMPTY = "—";

/// Column head of the measure, as the tables name it.
export const UNIT_HEADS: Readonly<Record<Unit, string>> = {
  tokens: "Fresh tokens",
  weighted: "Weighted",
  cost: "Cost",
};

function dollars(value: number): string {
  if (value >= 1000) return `$${Math.round(value).toLocaleString("en-US")}`;
  return `$${value.toFixed(value >= 100 ? 0 : 2)}`;
}

export function formatValue(unit: Unit, value: number | null): string {
  if (value === null) return EMPTY;
  return unit === "cost" ? dollars(value) : compactTokens(value);
}

export function formatShare(fraction: number | null): string {
  return fraction === null ? EMPTY : `${Math.round(fraction * 100)}%`;
}

/// How far `current` moved from `previous`, as a magnitude ("12%", "1.5 pts") plus its
/// direction. Null with nothing to compare against, including a relative change from zero.
export function formatDelta(
  delta: Delta,
  kind: "relative" | "points",
): { text: string; direction: "up" | "down" | "flat" } | null {
  const { current, previous } = delta;
  if (previous === null) return null;
  if (kind === "relative" && previous === 0 && current !== 0) return null;
  let change = 0;
  if (kind === "points") change = (current - previous) * 100;
  else if (previous !== 0) change = (current / previous - 1) * 100;
  const text =
    kind === "points" ? `${Math.abs(change).toFixed(1)} pts` : `${Math.abs(change).toFixed(0)}%`;
  // Half a unit either way rounds to no change.
  const direction = change > 0.5 ? "up" : change < -0.5 ? "down" : "flat";
  return { text, direction };
}

/// True in the cost measure while a figure of the page can reach a model without a rate,
/// inside the selection or outside it.
export function ratesMissing(view: StatsView): boolean {
  return view.unit === "cost" && view.unpriced.length > 0;
}

/// True in the cost measure while no model in the selection has a rate, when a total of zero
/// would read as "this was free". An unrated model used only outside the selection does not count.
export function nothingPriced(view: StatsView): boolean {
  if (!ratesMissing(view) || view.kpis.value.current !== 0) return false;
  return view.models.some((row) => view.unpriced.includes(row.model));
}

/// A total of the whole selection in the current measure.
export function selectionText(view: StatsView): (value: number) => string {
  const unpriced = nothingPriced(view);
  return (value) => formatValue(view.unit, unpriced ? null : value);
}

/// A figure of one part: a day, a bar, a weekday, an hour or a plan. It may lie outside the
/// selection, so while any model has no rate its zero may be that model's usage: a dash.
export function measureText(view: StatsView): (value: number | null) => string {
  const gaps = ratesMissing(view);
  return (value) => formatValue(view.unit, gaps && value === 0 ? null : value);
}

/// The relative change of a total in the current measure; none where either side may be a
/// zero standing for usage without a rate.
export function measureDelta(view: StatsView, delta: Delta): ReturnType<typeof formatDelta> {
  if (nothingPriced(view) || (ratesMissing(view) && delta.previous === 0)) return null;
  return formatDelta(delta, "relative");
}
