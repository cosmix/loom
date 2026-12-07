import { stacked, type DayTotal } from "@/lib/statistics/daily";
import { dateOf, mondayOf, type Day } from "@/lib/statistics/days";
import { bucketLabel } from "@/lib/statistics/labels";
import type { Bucket } from "@/lib/statistics/params";
import type { DaySpan } from "@/lib/statistics/select";
import type { StatsView } from "@/lib/statistics/view";

/// The first day of the bucket holding `day`.
function bucketStart(day: Day, bucket: Bucket): Day {
  if (bucket === "day") return day;
  if (bucket === "week") return mondayOf(day);
  return day - dateOf(day).getDate() + 1;
}

function bucketOf(
  days: readonly Day[],
  totals: ReadonlyMap<Day, DayTotal>,
  bucket: Bucket,
  order: readonly string[],
): StatsView["buckets"][number] {
  const first = days[0];
  const last = days[days.length - 1];
  const plans = new Set<number>();
  const models = new Map<string, number>();
  let total = 0;
  for (const day of days) {
    const found = totals.get(day);
    if (!found) continue;
    total += found.value;
    for (const plan of found.plans) plans.add(plan);
    for (const [model, value] of found.byModel) {
      models.set(model, (models.get(model) ?? 0) + value);
    }
  }
  return {
    start: dateOf(first),
    end: dateOf(last),
    label: bucketLabel(bucket, first, last),
    plans: plans.size,
    total,
    byModel: stacked(models, order),
  };
}

/// The window cut into days, weeks from Monday or months, oldest first, empty
/// ones included. A bucket at either edge holds only the window's days.
export function bucketRows(
  totals: ReadonlyMap<Day, DayTotal>,
  window: DaySpan,
  bucket: Bucket,
  order: readonly string[],
): StatsView["buckets"] {
  const groups: Day[][] = [];
  let current: Day | null = null;
  for (let day = window.from; day <= window.to; day++) {
    const start = bucketStart(day, bucket);
    if (start !== current) {
      groups.push([]);
      current = start;
    }
    groups[groups.length - 1].push(day);
  }
  return groups.map((days) => bucketOf(days, totals, bucket, order));
}
