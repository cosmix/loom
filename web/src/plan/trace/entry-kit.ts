import type { Finding, FindingGroup, TraceFinding, TraceView } from "@/plan/api/schema-trace";

// Ledger entries and groups built for tests, so a count under test never depends on which entries
// the shared trace fixture happens to carry.

/** An open, ungrouped entry of normal importance; any field of the entry or its finding replaced. */
export function ledgerEntry(
  overrides: Partial<Finding> & Partial<Omit<TraceFinding, "finding">> = {},
): TraceFinding {
  const { state = "open", plan = null, heading = null, ...finding } = overrides;
  const id = finding.id ?? "F-1";
  return {
    finding: {
      id,
      title: `Entry ${id}`,
      text: `The text of ${id}.`,
      where: null,
      source: null,
      group: null,
      importance: "normal",
      status: { kind: "open", detail: null },
      decided_by: null,
      note: null,
      sorted: true,
      pinned: false,
      ...finding,
    },
    state,
    plan,
    heading,
  };
}

/** An unpinned group of normal importance holding `members`. */
export function ledgerGroup(overrides: Partial<FindingGroup> = {}): FindingGroup {
  const id = overrides.id ?? "G-1";
  return {
    id,
    title: `Group ${id}`,
    summary: `The summary of ${id}.`,
    importance: "normal",
    pinned: false,
    members: [],
    ...overrides,
  };
}

/**
 * Replaces the trace's ledger and its heading map: each heading named in `mapped` (by anchor) lists
 * those entry ids, every other heading none.
 */
export function mapLedger(
  view: TraceView,
  findings: TraceFinding[],
  mapped: Record<string, string[]>,
  groups: FindingGroup[] = [],
): TraceView {
  view.findings = findings;
  view.finding_groups = groups;
  for (const heading of view.headings) heading.findings = mapped[heading.anchor] ?? [];
  return view;
}
