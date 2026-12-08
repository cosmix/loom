import { describe, expect, it } from "vitest";

import checklistFixture from "@/plan/api/fixtures/checklist.json";
import traceFixture from "@/plan/api/fixtures/trace.json";
import { checklistViewSchema, type ChecklistView } from "@/plan/api/schema";
import { traceViewSchema, type DocRole, type SettleState } from "@/plan/api/schema-trace";
import { ledgerEntry } from "@/plan/trace/entry-kit";

import { groupOfPathname, rowGlyph, spineGroups, summaryPathnameOfSource } from "./spine-model";

it.each([
  ["/f/atlas/vision", "vision"],
  ["/f/atlas/product", "product"],
  ["/f/atlas/product/section_01", "product"],
  ["/f/atlas/engineering/atlas-01", "plans"],
  ["/f/atlas/plans/atlas-01", "plans"],
  ["/f/atlas/metaplan", "metaplan"],
  ["/f/atlas/coverage", "product"],
  ["/f/atlas/findings", "plans"],
])("selects the group of %s", (pathname, group) => {
  expect(groupOfPathname(pathname)).toBe(group);
});

it("selects no group for the removed Pressure and Run pages", () => {
  expect(groupOfPathname("/f/atlas/pressure")).toBeNull();
  expect(groupOfPathname("/f/atlas/run")).toBeNull();
});

it.each([
  ["/f/atlas/source/product/atlas/index.md", "vision"],
  ["/f/atlas/source/product/atlas/section_02.md", "product"],
  ["/f/atlas/source/plans/atlas/index.md", "metaplan"],
  ["/f/atlas/source/plans/atlas/archive/REVIEW-DONE-PLAN-x.md", "plans"],
  ["/f/atlas/source/plans/atlas/archive/REVIEW-PLAN-x.md", "plans"],
  ["/f/atlas/source/plans/atlas/PLAN-x.md", "plans"],
  ["/f/atlas/source/plans/atlas/IN_PROGRESS-PLAN-x.md", "plans"],
  ["/f/atlas/source/plans/atlas/DONE-PLAN-x.md", "plans"],
])("selects the group of the document shown at %s", (pathname, group) => {
  expect(groupOfPathname(pathname)).toBe(group);
});

it("selects no group for a stray file under the plans folder", () => {
  expect(groupOfPathname("/f/atlas/source/plans/atlas/METAPLAN.md")).toBeNull();
  expect(groupOfPathname("/f/atlas/source/plans/atlas/briefs/common.md")).toBeNull();
});

it("selects no group for a source path it cannot read", () => {
  expect(groupOfPathname("/f/atlas/source/product/atlas/%E0%A4%A.md")).toBeNull();
  expect(groupOfPathname("/f/atlas/source")).toBeNull();
  expect(groupOfPathname("/f/atlas/source/knowledge/x.md")).toBeNull();
});

it.each([
  "/f/atlas/source/product/other/section_01.md",
  "/f/atlas/source/product/other/index.md",
  "/f/atlas/source/plans/other/PLAN-x.md",
  "/f/atlas/source/plans/PLAN-x.md",
])("selects no group for the foreign-feature document at %s", (pathname) => {
  expect(groupOfPathname(pathname)).toBeNull();
});

function atlas(patch: Record<string, unknown> = {}): ChecklistView {
  const section = (number: string, written: boolean) => ({
    number,
    name: `Section ${number}`,
    written,
    open_questions: 0,
  });
  return checklistViewSchema.parse({
    ...checklistFixture.checklists[0]!,
    feature: "atlas",
    sections: [section("01", true), section("02", false)],
    plan_rows: [
      {
        slug: "x y",
        path: "doc/plans/atlas/IN_PROGRESS-PLAN-x y.md",
        title: "X",
        state: "running",
        pressure_date: null,
        listed: true,
      },
    ],
    metaplans: [{ path: "doc/plans/atlas/index.md", title: "Roadmap" }],
    ...patch,
  });
}

/** A loaded trace with no document entries: every written document is never settled. */
const noDocumentsTrace = traceViewSchema.parse({ ...structuredClone(traceFixture), documents: [] });

it.each([
  ["/f/atlas/source/product/atlas/index.md", "/f/atlas/vision"],
  ["/f/atlas/source/product/atlas/section_01.md", "/f/atlas/product/section_01"],
  ["/f/atlas/source/plans/atlas/IN_PROGRESS-PLAN-x%20y.md", "/f/atlas/engineering/x%20y"],
  ["/f/atlas/source/plans/atlas/index.md", "/f/atlas/metaplan"],
  // not written: the child is listed, not linked
  ["/f/atlas/source/product/atlas/section_02.md", null],
  ["/f/atlas/source/product/atlas/section_09.md", null],
  ["/f/atlas/source/product/atlas/notes.md", null],
  ["/f/atlas/source/plans/atlas/PLAN-other.md", null],
  ["/f/atlas/source/product/atlas/%E0%A4%A.md", null],
  ["/f/atlas/vision", null],
])("maps the source route %s to the summary route %s", (pathname, expected) => {
  expect(summaryPathnameOfSource(atlas(), pathname)).toBe(expected);
});

it.each([
  "/f/atlas/source/product/other/section_01.md",
  "/f/atlas/source/product/other/index.md",
  "/f/atlas/source/plans/other/IN_PROGRESS-PLAN-x%20y.md",
  "/f/atlas/source/plans/other/index.md",
])("maps no summary route for the foreign-feature source route %s", (pathname) => {
  expect(summaryPathnameOfSource(atlas(), pathname)).toBeNull();
});

it("maps a metaplan file the checklist does not list to no summary route", () => {
  expect(summaryPathnameOfSource(atlas(), "/f/atlas/source/plans/atlas/round%202.md")).toBeNull();
});

describe("the row glyph", () => {
  const glyph = (
    planState: string | null,
    settle: SettleState | null,
    written = true,
    role: DocRole = "section",
  ) => rowGlyph({ planState, settle, written, role });

  it("goes by precedence: running, attention, settled, done, not written, draft", () => {
    expect(glyph("running", "settled")).toEqual({ kind: "running", word: "Running" });
    expect(glyph(null, "settled")).toEqual({ kind: "settled", word: "Settled" });
    expect(glyph("done", null)).toEqual({ kind: "done", word: "Done" });
    expect(glyph(null, null, false)).toEqual({ kind: "not-written", word: null });
    expect(glyph(null, "draft")).toEqual({ kind: "draft", word: "Draft" });
  });

  it("turns amber, with the state's own words, for a document that moved since settling", () => {
    expect(glyph(null, "revised")).toEqual({
      kind: "attention",
      word: "Changed since you settled it",
    });
    expect(glyph(null, "stub_changed").word).toBe("Changed since you settled it");
    expect(glyph("written", "upstream_changed", true, "plan")).toEqual({
      kind: "attention",
      word: "Spec changed since you settled it",
    });
    // A moved settle state outranks a plan's own done check.
    expect(glyph("done", "revised").kind).toBe("attention");
  });

  it("names a draft only once the trace says so, and a retired plan before anything else", () => {
    expect(glyph("written", null)).toEqual({ kind: "draft", word: null });
    expect(glyph("retired", "settled")).toEqual({ kind: "retired", word: "Retired" });
  });

  it("gives each spine row exactly one glyph, from the trace", () => {
    const trace = traceViewSchema.parse(structuredClone(traceFixture));
    const rows = spineGroups(atlas(), trace);
    const product = rows.find((group) => group.id === "product")!;
    expect(product.children[0]!.glyph).toBeNull();
    expect(product.children[1]!.glyph?.kind).toBe("draft");
    expect(product.children[2]!.glyph).toEqual({ kind: "not-written", word: null });
    expect(rows.find((group) => group.id === "vision")!.glyph).not.toBeNull();
    expect(product.glyph).toBeNull();
  });
});

describe("a plan row's slug", () => {
  it("drops the feature prefix from a plan's slug and keeps the full slug in the row's title", () => {
    const row = { ...atlas().plan_rows[0]!, slug: "atlas-03", state: "written" };
    const plans = spineGroups(atlas({ plan_rows: [row] })).find((group) => group.id === "plans")!;
    // The last child is the Findings instrument; the plan rows come before it.
    expect(plans.children.at(-2)).toMatchObject({ name: "03", title: "atlas-03" });
  });
});

describe("group attention", () => {
  it.each(["active", "gap", "optional"])(
    "keeps the %s server mark despite unsettled children",
    (mark) => {
      const steps = checklistFixture.checklists[0]!.steps.map((step) => ({ ...step, mark }));
      const groups = spineGroups(atlas({ steps }));
      for (const id of ["product", "plans"]) {
        expect(groups.find((group) => group.id === id)).toMatchObject({ mark, glyph: null });
      }
    },
  );

  it("keeps the done check when plans are done or retired, ignoring instrument rows", () => {
    const base = atlas();
    const plan_rows = ["done", "retired"].map((state) => ({ ...base.plan_rows[0]!, state }));
    const steps = base.steps.map((step) => ({ ...step, mark: "done" }));
    const group = spineGroups(atlas({ plan_rows, steps })).find((group) => group.id === "plans")!;
    expect(group.glyph).toBeNull();
    expect(group.children.map((child) => child.glyph?.kind ?? null)).toEqual([
      "done",
      "retired",
      null,
    ]);
  });

  it.each(["product", "plans"])(
    "flags written but never settled %s documents without a trace",
    (id) => {
      const steps = checklistFixture.checklists[0]!.steps.map((step) => ({
        ...step,
        mark: "done",
      }));
      const base = atlas();
      const plan_rows = base.plan_rows.map((plan) => ({ ...plan, state: "written" }));
      const group = spineGroups(atlas({ plan_rows, steps }), noDocumentsTrace).find(
        (group) => group.id === id,
      )!;
      expect(group.glyph).toEqual({ kind: "attention", word: "Not all settled" });
    },
  );

  it.each(["product", "plans"])(
    "draws no attention on a done %s head while the trace is unknown, and does once it answers",
    (id) => {
      const steps = checklistFixture.checklists[0]!.steps.map((step) => ({
        ...step,
        mark: "done",
      }));
      const plan_rows = atlas().plan_rows.map((plan) => ({ ...plan, state: "written" }));
      const checklist = atlas({ plan_rows, steps });
      const headOf = (view: ReturnType<typeof traceViewSchema.parse> | null) =>
        spineGroups(checklist, view).find((group) => group.id === id)!;

      expect(headOf(null).glyph).toBeNull();
      const known = traceViewSchema.parse(structuredClone(traceFixture));
      expect(headOf(known).glyph).toEqual({ kind: "attention", word: "Not all settled" });
    },
  );
});

describe("the instrument rows", () => {
  const trace = traceViewSchema.parse(structuredClone(traceFixture));
  const groupOf = (rows: ReturnType<typeof spineGroups>, id: string) =>
    rows.find((group) => group.id === id)!;

  it("close their groups: Coverage ends Product spec and Findings ends Plans", () => {
    const rows = spineGroups(atlas(), trace);
    expect(rows.map((group) => group.id)).toEqual(["vision", "product", "metaplan", "plans"]);
    const coverage = groupOf(rows, "product").children.at(-1)!;
    expect(coverage).toMatchObject({
      key: "coverage",
      name: "Coverage",
      to: "/f/atlas/coverage",
      style: "plain",
      glyph: null,
      instrument: { id: "coverage" },
    });
    const findings = groupOf(rows, "plans").children.at(-1)!;
    expect(findings).toMatchObject({
      key: "findings",
      name: "Findings",
      to: "/f/atlas/findings",
      glyph: null,
      instrument: { id: "findings" },
    });
    // A document row reads no instrument.
    const documents = rows.flatMap((group) => group.children.slice(0, -1));
    expect(documents.every((child) => child.instrument === null)).toBe(true);
    expect(groupOf(rows, "vision").children).toEqual([]);
    expect(groupOf(rows, "metaplan").children).toEqual([]);
  });

  it("read the trace's figures, and nothing before the trace loads", () => {
    const findingsLedger = [
      ledgerEntry({ id: "F-1" }),
      ledgerEntry({ id: "F-2", state: "dropped" }),
    ];
    const loaded = spineGroups(atlas(), { ...trace, findings: findingsLedger });
    // The fixture: four headings, all covered. The ledger: one open entry and one dropped.
    expect(groupOf(loaded, "product").children.at(-1)!.instrument).toMatchObject({
      id: "coverage",
      reading: { covered: 4, total: 4, gaps: [] },
    });
    expect(groupOf(loaded, "plans").children.at(-1)!.instrument).toMatchObject({
      id: "findings",
      reading: { open: 1, decided: 1 },
    });

    const waiting = spineGroups(atlas());
    expect(groupOf(waiting, "product").children.at(-1)!.instrument).toEqual({
      id: "coverage",
      reading: null,
    });
    expect(groupOf(waiting, "plans").children.at(-1)!.instrument).toEqual({
      id: "findings",
      reading: null,
    });
  });
});
