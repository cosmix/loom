import type { UpkeepRow } from "@/api/statistics";
import {
  inSpan,
  onClock,
  projectChosen,
  type DaySpan,
  type Filters,
} from "@/lib/statistics/select";
import { placeAt } from "@/lib/statistics/slices";
import type { StatsView } from "@/lib/statistics/view";
import { fresh } from "@/lib/tokens";

const TRIGGERS = ["background", "button", "refinement"] as const;

/// The planner's summary rebuilds in the selection, in fresh tokens per project
/// and trigger, largest project first. Another trigger is left out.
export function upkeepRows(
  rows: readonly UpkeepRow[],
  span: DaySpan,
  filters: Filters,
): StatsView["upkeep"] {
  const projects = new Map<string, StatsView["upkeep"][number]>();
  for (const row of rows) {
    const trigger = TRIGGERS.find((name) => name === row.trigger);
    const place = placeAt(row.at);
    if (!trigger || !projectChosen(filters, row.project)) continue;
    if (!inSpan(place.day, span) || !onClock(place, filters)) continue;
    let entry = projects.get(row.project);
    if (!entry) {
      entry = {
        project: row.project,
        byTrigger: { background: 0, button: 0, refinement: 0 },
        total: 0,
      };
      projects.set(row.project, entry);
    }
    const tokens = fresh(row.tokens);
    entry.byTrigger[trigger] += tokens;
    entry.total += tokens;
  }
  return [...projects.values()].sort(
    (a, b) => b.total - a.total || a.project.localeCompare(b.project),
  );
}
