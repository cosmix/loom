import { inSpan, onClock, type DaySpan, type Filters } from "@/lib/statistics/select";
import type { Slice } from "@/lib/statistics/slices";
import type { StatsView } from "@/lib/statistics/view";
import { maxOf } from "@/lib/tokens";

/// Agent seconds by weekday and hour over the window's slices, whatever the
/// weekday and hour selection; `peak` is the largest selected cell.
export function heatView(
  slices: readonly Slice[],
  span: DaySpan,
  filters: Filters,
): StatsView["heat"] {
  const cells = Array.from({ length: 7 }, () => Array<number>(24).fill(0));
  for (const slice of slices) {
    if (inSpan(slice.day, span)) cells[slice.weekday][slice.hour] += slice.agent;
  }
  let peak: { day: number; hour: number } | null = null;
  let best = 0;
  for (let day = 0; day < 7; day++) {
    for (let hour = 0; hour < 24; hour++) {
      if (cells[day][hour] > best && onClock({ weekday: day, hour }, filters)) {
        best = cells[day][hour];
        peak = { day, hour };
      }
    }
  }
  return { cells, max: maxOf(cells.map((row) => maxOf(row))), peak };
}
