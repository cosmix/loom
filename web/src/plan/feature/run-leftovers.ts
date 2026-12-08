import type { ChecklistView } from "@/plan/api/schema";
import type { TraceFinding, TraceView } from "@/plan/api/schema-trace";
import {
  findingsById,
  groupImportance,
  isOpen,
  runOf,
  shortRun,
} from "@/plan/trace/findings-model";
import { shortSlug } from "@/plan/trace/model";

/** What a completed run left for the reader: its groups still open, and the important ones. */
export interface RunLeftovers {
  groups: number;
  important: number;
}

/**
 * The entries the newest completed plan's run review filed. The `Source:` line has no date and an
 * import appends, so the plan whose first entry sits later in the ledger ran later.
 */
function newestRun(trace: TraceView, checklist: ChecklistView): TraceFinding[] {
  const { feature, plan_rows } = checklist;
  const done = new Set(
    plan_rows.filter((row) => row.state === "done").map((row) => shortSlug(feature, row.slug)),
  );
  const runs = new Map<string, TraceFinding[]>();
  for (const entry of trace.findings) {
    const run = runOf(entry.finding.source);
    const plan = run === null ? null : shortRun(run, feature);
    if (plan === null || !done.has(plan)) continue;
    const entries = runs.get(plan);
    if (entries) entries.push(entry);
    else runs.set(plan, [entry]);
  }
  return [...runs.values()].at(-1) ?? [];
}

/**
 * The open entries of the newest completed run, counted by group: an ungrouped entry counts as
 * one, and a group is important by its shown importance. Null when that run left nothing open.
 */
export function runLeftovers(trace: TraceView, checklist: ChecklistView): RunLeftovers | null {
  const open = newestRun(trace, checklist).filter(isOpen);
  if (open.length === 0) return null;
  const byId = findingsById(trace);
  const groups = new Map(trace.finding_groups.map((group) => [group.id, group]));
  const important = new Map<string, boolean>();
  for (const { finding } of open) {
    const group = finding.group === null ? undefined : groups.get(finding.group);
    const importance = group ? groupImportance(group, byId) : finding.importance;
    important.set(group?.id ?? finding.id, importance === "high");
  }
  return { groups: important.size, important: [...important.values()].filter(Boolean).length };
}
