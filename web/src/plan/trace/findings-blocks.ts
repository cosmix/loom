import type { FindingGroup, Importance, TraceFinding, TraceView } from "@/plan/api/schema-trace";
import { plural } from "@/plan/ui/plural";

import {
  findingsById,
  groupIsOpen,
  IMPORTANCE_RANK,
  isOpen,
  runOf,
  shortRun,
} from "./findings-model";

// The Findings page as data: the four filter tiles, the blocks (a group, the entries not sorted
// yet, the entries in no group), the scope each block's actions take and the words of its meta line.

export type Tile = "open" | "planned" | "done" | "closed";

export const TILES: readonly { id: Tile; label: string }[] = [
  { id: "open", label: "Open" },
  { id: "planned", label: "Planned" },
  { id: "done", label: "Done" },
  { id: "closed", label: "Closed" },
];

/** The tile that counts an entry: dropped, closed and duplicate entries are all Closed. */
export function tileOf(entry: TraceFinding): Tile {
  const { state } = entry;
  return state === "open" || state === "planned" || state === "done" ? state : "closed";
}

export function tileCounts(trace: TraceView): Record<Tile, number> {
  const counts: Record<Tile, number> = { open: 0, planned: 0, done: 0, closed: 0 };
  for (const entry of trace.findings) counts[tileOf(entry)] += 1;
  return counts;
}

/** Whether Claude's sort closed the entry, so it sits at the foot of its block. */
export function closedByClaude(entry: TraceFinding): boolean {
  return entry.state === "closed" && entry.finding.decided_by === "claude";
}

/** Whether the server's sort would take the entry: open, unpinned and not sorted yet. */
export function awaitsSort({ finding }: TraceFinding): boolean {
  return !finding.sorted && !finding.pinned && finding.status.kind === "open";
}

interface BlockBase {
  key: string;
  title: string;
  /** Every entry of the block, in ledger order, whatever its state. */
  entries: TraceFinding[];
}

export type Block =
  | (BlockBase & { kind: "group"; group: FindingGroup; importance: Importance })
  | (BlockBase & { kind: "unsorted" | "loose" });

/** The blocks in page order: not sorted yet, the groups by importance, then the ungrouped. */
export function blocksOf(trace: TraceView): Block[] {
  const byId = findingsById(trace);
  const groupIds = new Set(trace.finding_groups.map((group) => group.id));
  const loose = trace.findings.filter(
    ({ finding }) => finding.group === null || !groupIds.has(finding.group),
  );
  const groups = trace.finding_groups.map((group): Block => ({
    kind: "group",
    key: group.id,
    title: group.title,
    group,
    importance: group.importance,
    entries: group.members.flatMap((id) => byId.get(id) ?? []),
  }));
  const rank = (block: Block) => (block.kind === "group" ? IMPORTANCE_RANK[block.importance] : 0);
  const blocks: Block[] = [
    {
      kind: "unsorted",
      key: "unsorted",
      title: "Not sorted yet",
      entries: loose.filter(awaitsSort),
    },
    ...groups.sort((a, b) => rank(a) - rank(b)),
    {
      kind: "loose",
      key: "loose",
      title: "Not in a group",
      entries: loose.filter((entry) => !awaitsSort(entry)),
    },
  ];
  return blocks.filter((block) => block.entries.length > 0);
}

export interface BlockView {
  block: Block;
  rows: TraceFinding[];
  /** Claude's closures, drawn at the foot; listed under Open and Closed. */
  claude: TraceFinding[];
}

/** The blocks that hold a row in the chosen tile, with what each draws. */
export function viewOf(blocks: readonly Block[], tile: Tile): BlockView[] {
  const footed = tile === "open" || tile === "closed";
  return blocks.flatMap((block) => {
    if (!block.entries.some((entry) => tileOf(entry) === tile)) return [];
    return [
      {
        block,
        rows: block.entries.filter((e) => tileOf(e) === tile && !closedByClaude(e)),
        claude: footed ? block.entries.filter(closedByClaude) : [],
      },
    ];
  });
}

/**
 * What a block's actions take: a group's open, planned and done members (set-aside ones are left
 * alone), and the open entries of the two blocks that are no group.
 */
export function blockIds(block: Block): string[] {
  const taken =
    block.kind === "group"
      ? block.entries.filter((entry) => tileOf(entry) !== "closed")
      : block.entries.filter(isOpen);
  return taken.map(({ finding }) => finding.id);
}

/** What a block's Drop and Plan a fix take: `blockIds` without what a plan has finished. */
export function actionIds(block: Block): string[] {
  const done = block.entries.filter((entry) => entry.state === "done");
  const finished = new Set(done.map(({ finding }) => finding.id));
  return blockIds(block).filter((id) => !finished.has(id));
}

/**
 * What a Drop over a ticked selection takes: the open and planned entries among `ids`. A closure,
 * a dropped entry or one a plan finished keeps what became of it.
 */
export function droppableIds(trace: TraceView, ids: readonly string[]): string[] {
  const byId = findingsById(trace);
  return ids.filter((id) => {
    const entry = byId.get(id);
    return entry !== undefined && (tileOf(entry) === "open" || tileOf(entry) === "planned");
  });
}

/** The open members of every open group whose importance is high, in ledger order. */
export function importantIds(trace: TraceView): string[] {
  const byId = findingsById(trace);
  const wanted = new Set(
    trace.finding_groups
      .filter((g) => groupIsOpen(g, byId) && g.importance === "high")
      .flatMap((g) => g.members),
  );
  return trace.findings
    .filter((entry) => isOpen(entry) && wanted.has(entry.finding.id))
    .map(({ finding }) => finding.id);
}

/**
 * What the ledger holds, in one line: "12 findings in 4 groups, 3 not sorted yet". The last count
 * is the server's, which leaves out entries that are no longer open.
 */
export function ledgerLine(trace: TraceView, blocks: readonly Block[]): string {
  const groups = blocks.filter((block) => block.kind === "group").length;
  const { unsorted } = trace.findings_sort;
  const held = plural(trace.findings.length, "finding");
  const grouped = groups > 0 ? `${held} in ${plural(groups, "group")}` : held;
  return unsorted > 0 ? `${grouped}, ${unsorted} not sorted yet` : grouped;
}

/** The repository path of a `Where:` line, without its line number; null for `<plan> › <stage>`. */
export function placeOf(where: string | null): string | null {
  if (where === null || where.includes("›")) return null;
  return where.replace(/:\d+(?:-\d+)?$/, "");
}

/** The path every entry of the block names, else null. */
export function commonPlace(entries: readonly TraceFinding[]): string | null {
  const places = new Set(entries.map(({ finding }) => placeOf(finding.where)));
  const [only] = places;
  return places.size === 1 ? (only ?? null) : null;
}

/** "from run 03-x" or "from runs 03-x, 04-y"; null when no entry came from a run review. */
export function runsLine(entries: readonly TraceFinding[], feature: string): string | null {
  const runs = new Set(
    entries.flatMap(({ finding }) => {
      const run = runOf(finding.source);
      return run === null ? [] : [shortRun(run, feature)];
    }),
  );
  if (runs.size === 0) return null;
  return `from ${runs.size === 1 ? "run" : "runs"} ${[...runs].join(", ")}`;
}

/** "2 planned in <plan>" per plan, then "3 closed by Claude". */
export function mixParts(entries: readonly TraceFinding[]): string[] {
  const planned = new Map<string | null, number>();
  for (const entry of entries) {
    if (entry.state === "planned") planned.set(entry.plan, (planned.get(entry.plan) ?? 0) + 1);
  }
  const parts = [...planned].map(([plan, count]) =>
    plan === null ? `${count} planned` : `${count} planned in ${plan}`,
  );
  const closed = entries.filter(closedByClaude).length;
  return closed > 0 ? [...parts, `${closed} closed by Claude`] : parts;
}
