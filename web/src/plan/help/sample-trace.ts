import { traceViewSchema, type FindingState, type TraceView } from "@/plan/api/schema-trace";
import { samplePath } from "@/plan/help/sample";

// The trace behind the Help scene's spine, so its Coverage and Findings wells show readings
// without a request. It matches the scene's checklist (`getting-around-scene.tsx`): five written
// sections and a stub, and two plans. Two headings are covered by no plan (sections 03 and 04),
// two findings are open (one group of them) and two decided, three from one run review.

const FEATURE = "atlas";
const LOOP_FILE = `plans/${FEATURE}/PLAN-atlas-01-loop.md`;
const SYNC_FILE = `plans/${FEATURE}/PLAN-atlas-02-sync.md`;
const RUN_SOURCE = "REVIEW-PLAN-atlas-01-loop.md#open-findings (build, 1a2b3c4d5e6f)";

export const SAMPLE_SECTIONS = [
  { number: "01", name: "Project map", written: true },
  { number: "02", name: "Search", written: true },
  { number: "03", name: "Archive", written: true },
  { number: "04", name: "Sharing", written: true },
  { number: "05", name: "Settings", written: true },
  { number: "06", name: "Exports", written: false },
] as const;

/** The scene's plans, with paths under the docs root in force when a scene mounts. */
export function samplePlans() {
  return [
    {
      slug: "atlas-01-loop",
      path: samplePath(LOOP_FILE),
      title: "Project map",
      pressure: "2026-10-30",
    },
    { slug: "atlas-02-sync", path: samplePath(SYNC_FILE), title: "Search", pressure: null },
  ] as const;
}

const SETTLED = { body: "aaaaaaaaaaaa", stub: null, upstream: null };

function sectionPath(number: string): string {
  return samplePath(`product/${FEATURE}/section_${number}.md`);
}

function document(path: string, role: "section" | "plan", title: string, unwritten: boolean) {
  const number = /section_(\d+)\.md$/.exec(path)?.[1];
  return {
    path,
    role,
    title,
    progress: unwritten ? "stub" : "written",
    settle: "settled",
    settleable: !unwritten,
    stub: null,
    number: number === undefined ? null : Number(number),
    slug: role === "plan" ? (/PLAN-(.+)\.md$/.exec(path)?.[1] ?? null) : null,
    bundle: [],
    my_calls: 0,
    open_questions: 0,
    current: SETTLED,
  };
}

/** A heading of a section, covered by the plan at `plan` or by none. */
function heading(number: string, anchor: string, plan: string | null) {
  return {
    path: sectionPath(number),
    anchor,
    title: anchor.replace(/^./, (first) => first.toUpperCase()),
    covered_by:
      plan === null ? [] : [{ kind: "plan", path: plan, anchor: null, slug: null, stage: null }],
    findings: [],
  };
}

/** A finding as the spine's well reads it: its trace state and who filed it. */
function finding(id: string, title: string, state: FindingState, source: string | null) {
  const kind = state === "dropped" ? "dropped" : "open";
  return {
    finding: {
      id,
      title,
      text: title,
      where: null,
      source,
      group: state === "open" ? "G-1" : null,
      importance: "normal",
      status: { kind, detail: kind === "open" ? null : "sample" },
      decided_by: null,
      note: null,
      sorted: true,
      pinned: false,
    },
    state,
    plan: state === "done" ? "atlas-02-sync" : null,
    heading: null,
  };
}

const SAMPLE_GROUP = {
  id: "G-1",
  title: "What search and pinning lose",
  summary: "Archived and pinned work drops out of view.",
  importance: "normal",
  pinned: false,
  members: ["F-1", "F-2"],
};

/** The trace the spine reads, built when a scene mounts so its paths follow the docs root. */
export function sampleTrace(): TraceView {
  const plans = samplePlans();
  const [loop, sync] = [plans[0].path, plans[1].path];
  return traceViewSchema.parse({
    documents: [
      ...SAMPLE_SECTIONS.map(({ number, name, written }) =>
        document(sectionPath(number), "section", name, !written),
      ),
      ...plans.map(({ path, title }) => document(path, "plan", title, false)),
    ],
    headings: [
      heading("01", "overview", loop),
      heading("01", "navigation", loop),
      heading("01", "pinning", loop),
      heading("02", "queries", sync),
      heading("02", "filters", sync),
      heading("03", "archive", loop),
      heading("03", "restore", null),
      heading("03", "retention", loop),
      heading("04", "links", sync),
      heading("04", "access", null),
      heading("05", "themes", sync),
      heading("05", "shortcuts", sync),
    ],
    entries: [],
    findings: [
      finding("F-1", "Search ignores archived work", "open", RUN_SOURCE),
      finding("F-2", "Pinned maps lose their order", "open", RUN_SOURCE),
      finding("F-3", "Rename the sync flag", "done", RUN_SOURCE),
      finding("F-4", "Settings copy is long", "dropped", null),
    ],
    finding_groups: [SAMPLE_GROUP],
    findings_sort: { state: "idle", detail: null, unsorted: 0 },
    ledger_hash: null,
    gaps: [],
    frontier: [],
    problems: [],
  });
}
