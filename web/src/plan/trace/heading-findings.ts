import type { TraceHeading, TraceView } from "@/plan/api/schema-trace";
import { featureHref } from "@/plan/feature/use-feature";

import { findingsById, isOpen } from "./findings-model";

// The open findings mapped to a spec heading, as the Coverage rows and an opened passage show
// them. Labels are agent-written: callers render them as text (`Untrusted`).

export interface HeadingFinding {
  id: string;
  /** The title of the finding's group, or its own while it is in none. */
  label: string;
}

/** The heading's open findings in the trace's order. */
export function openAt(trace: TraceView, heading: TraceHeading): HeadingFinding[] {
  const byId = findingsById(trace);
  const titles = new Map(trace.finding_groups.map((group) => [group.id, group.title]));
  return heading.findings.flatMap((id) => {
    const entry = byId.get(id);
    if (entry === undefined || !isOpen(entry)) return [];
    const { group, title } = entry.finding;
    return [{ id, label: (group === null ? undefined : titles.get(group)) ?? title }];
  });
}

/** The finding's row on the feature's Findings page. */
export function findingHref(feature: string, id: string): string {
  return `${featureHref(feature, "findings")}#finding-${encodeURIComponent(id)}`;
}
