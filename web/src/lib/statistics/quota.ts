import type { QuotaSeries } from "@/api/statistics";
import { inSpan, type DaySpan } from "@/lib/statistics/select";
import { placeAt } from "@/lib/statistics/slices";
import type { StatsView } from "@/lib/statistics/view";

/// A window counts as tight at or above this share of the quota.
export const TIGHT_PERCENT = 90;

function median(values: readonly number[]): number | null {
  if (values.length === 0) return null;
  const sorted = [...values].sort((a, b) => a - b);
  const middle = Math.floor(sorted.length / 2);
  return sorted.length % 2 === 1 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
}

/// The seven-day readings of the window's days. It is a level, so the weekday,
/// hour, project and lane selections do not apply. A window's peak is the last
/// reading before a reset, and the latest reading stands for the open one.
export function quotaRows(series: readonly QuotaSeries[], span: DaySpan): StatsView["quota"] {
  return series.map(({ provider, plan, points }) => {
    const shown = points
      .filter((point) => point.window === "seven-day" && inSpan(placeAt(point.at).day, span))
      .map((point) => ({ at: point.at, usedPercent: point.used_percent, reset: point.reset }));
    const peaks = shown
      .filter((_, index) => index === shown.length - 1 || shown[index + 1].reset)
      .map((point) => point.usedPercent);
    return {
      provider,
      plan,
      points: shown,
      medianPeak: median(peaks),
      tightWindows: peaks.filter((peak) => peak >= TIGHT_PERCENT).length,
      latest: shown.length > 0 ? shown[shown.length - 1].usedPercent : null,
    };
  });
}
