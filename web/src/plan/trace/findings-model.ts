import type {
  FindingGroup,
  FindingState,
  Importance,
  TraceFinding,
  TraceView,
} from "@/plan/api/schema-trace";

// Pure reads of the findings ledger as the trace carries it: the words a state and an importance
// read as, the open counts, a group's shown importance and the source line of an entry. Finding text is agent-written; callers render the ledger's strings as text (`Untrusted`).

/** What an importance reads as on the page. */
export const IMPORTANCE_WORDS: Record<Importance, string> = {
  high: "Important",
  normal: "Worth doing",
  low: "Minor",
};

/** Sort rank, most important first. */
export const IMPORTANCE_RANK: Record<Importance, number> = { high: 0, normal: 1, low: 2 };

const STATE_WORDS: Record<FindingState, string> = {
  open: "Open",
  planned: "Planned",
  done: "Done",
  dropped: "Dropped",
  closed: "Closed",
  duplicate: "Duplicate",
};

/** The word a trace state reads as: Open, Planned, Done, Dropped, Closed, Duplicate. */
export function stateWord(state: FindingState): string {
  return STATE_WORDS[state];
}

/** Whether the entry is open (trace state `open`): what every "open" count counts (D7). */
export function isOpen(entry: TraceFinding): boolean {
  return entry.state === "open";
}

/** Entries in trace state `open`. */
export function openCount(trace: TraceView): number {
  return trace.findings.filter(isOpen).length;
}

/** The trace's entries by id. */
export function findingsById(trace: TraceView): Map<string, TraceFinding> {
  return new Map(trace.findings.map((entry): [string, TraceFinding] => [entry.finding.id, entry]));
}

/** The group's members that are in state open, in ledger order; unknown ids are skipped. */
function openMembers(group: FindingGroup, byId: Map<string, TraceFinding>): TraceFinding[] {
  return group.members.flatMap((id) => {
    const entry = byId.get(id);
    return entry !== undefined && isOpen(entry) ? [entry] : [];
  });
}

/**
 * A group's shown importance: its own when pinned; else the highest importance among its members in
 * state open; else its own.
 */
export function groupImportance(group: FindingGroup, byId: Map<string, TraceFinding>): Importance {
  if (group.pinned) return group.importance;
  const open = openMembers(group, byId);
  if (open.length === 0) return group.importance;
  return open
    .map((entry) => entry.finding.importance)
    .reduce((best, next) => (IMPORTANCE_RANK[next] < IMPORTANCE_RANK[best] ? next : best));
}

/** Whether the group has at least one member in state open. */
export function groupIsOpen(group: FindingGroup, byId: Map<string, TraceFinding>): boolean {
  return openMembers(group, byId).length > 0;
}

/**
 * The run review a `Source:` line names (`REVIEW-PLAN-x.md#open-findings (stage, hash)` gives
 * `REVIEW-PLAN-x`); null for no source or a source that is not a run review (`review 2026-11-06`).
 */
export function runOf(source: string | null): string | null {
  const file = /^(REVIEW-[^#\s]+?)(?:\.md)?(?:#|\s|$)/.exec(source ?? "")?.[1];
  return file ?? null;
}

/**
 * What a run review's stem reads as on the page: `REVIEW-PLAN-feat-x-03-summaries` in feature
 * `feat-x` gives `03-summaries`; a plan's lifecycle prefix (`DONE-`) comes off with `PLAN-`.
 */
export function shortRun(run: string, feature: string): string {
  const stem = run.replace(/^REVIEW-/, "").replace(/^(?:(?:IN_PROGRESS|DONE|RETIRED)-)?PLAN-/, "");
  return stem.startsWith(`${feature}-`) ? stem.slice(feature.length + 1) : stem;
}

/**
 * Where an entry came from in one muted line: `run <shortRun> › <stage>` for a run review source
 * (`run <shortRun>` when the source names no stage), else null.
 */
export function sourceLine(source: string | null, feature: string): string | null {
  const run = runOf(source);
  if (run === null) return null;
  const name = shortRun(run, feature);
  const stage = /\(([^,)]+),/.exec(source ?? "")?.[1];
  return stage === undefined ? `run ${name}` : `run ${name} › ${stage}`;
}
