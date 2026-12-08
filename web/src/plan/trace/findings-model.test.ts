import { describe, expect, it } from "vitest";

import {
  FINDING_STATES,
  type Finding,
  type FindingGroup,
  type FindingState,
  type Importance,
  type TraceFinding,
  type TraceView,
} from "@/plan/api/schema-trace";

import { dropReason, ledgerPath } from "./findings-actions";
import {
  findingsById,
  groupImportance,
  groupIsOpen,
  openCount,
  runOf,
  shortRun,
  sourceLine,
  stateWord,
} from "./findings-model";

function findingOf(id: string, importance: Importance, group: string | null = null): Finding {
  return {
    id,
    title: `Title ${id}`,
    text: `Text ${id}`,
    where: null,
    source: null,
    group,
    importance,
    status: { kind: "open", detail: null },
    decided_by: null,
    note: null,
    sorted: true,
    pinned: false,
  };
}

function ledgerEntry(
  id: string,
  state: FindingState = "open",
  importance: Importance = "normal",
  group: string | null = null,
): TraceFinding {
  return { finding: findingOf(id, importance, group), state, plan: null, heading: null };
}

function groupOf(
  id: string,
  members: string[],
  importance: Importance = "normal",
  pinned = false,
): FindingGroup {
  return { id, title: `Group ${id}`, summary: `Summary ${id}`, importance, pinned, members };
}

function traceOf(findings: TraceFinding[], groups: FindingGroup[] = []): TraceView {
  return {
    documents: [],
    headings: [],
    entries: [],
    findings,
    finding_groups: groups,
    findings_sort: { state: "idle", detail: null, unsorted: 0 },
    gaps: [],
    frontier: [],
    problems: [],
  };
}

describe("stateWord", () => {
  it("reads every trace state as its word", () => {
    expect(FINDING_STATES.map((state) => stateWord(state))).toEqual([
      "Open",
      "Planned",
      "Done",
      "Dropped",
      "Closed",
      "Duplicate",
    ]);
  });
});

describe("openCount and findingsById", () => {
  it("counts only entries in state open and indexes entries by finding id", () => {
    const trace = traceOf([
      ledgerEntry("F-1", "open"),
      ledgerEntry("F-2", "planned"),
      ledgerEntry("F-3", "open"),
    ]);
    expect(openCount(trace)).toBe(2);
    expect(findingsById(trace).get("F-2")?.state).toBe("planned");
    expect(findingsById(trace).has("F-9")).toBe(false);
  });
});

describe("groupImportance", () => {
  it("shows a pinned group's own importance over its open members", () => {
    const byId = findingsById(traceOf([ledgerEntry("F-1", "open", "high")]));
    expect(groupImportance(groupOf("G-1", ["F-1"], "low", true), byId)).toBe("low");
  });

  it("shows the highest importance among open members of an unpinned group", () => {
    const byId = findingsById(
      traceOf([ledgerEntry("F-1", "open", "normal"), ledgerEntry("F-2", "dropped", "high")]),
    );
    expect(groupImportance(groupOf("G-1", ["F-1", "F-2"], "low"), byId)).toBe("normal");
  });

  it("keeps the group's own importance when no member is open", () => {
    const byId = findingsById(traceOf([ledgerEntry("F-1", "closed", "high")]));
    expect(groupImportance(groupOf("G-1", ["F-1"], "low"), byId)).toBe("low");
  });
});

describe("groupIsOpen", () => {
  it("is false for a group whose members are all out of state open", () => {
    const byId = findingsById(traceOf([ledgerEntry("F-1", "duplicate", "high")]));
    expect(groupIsOpen(groupOf("G-1", ["F-1", "F-404"]), byId)).toBe(false);
  });
});

describe("sourceLine", () => {
  it("names the run and the stage a run review source names", () => {
    expect(
      sourceLine("REVIEW-PLAN-feat-x-03-summaries.md#open-findings (build, abc123)", "feat-x"),
    ).toBe("run 03-summaries › build");
  });

  it("names only the run when the source names no stage", () => {
    expect(sourceLine("REVIEW-PLAN-feat-x-03-summaries.md#open-findings", "feat-x")).toBe(
      "run 03-summaries",
    );
  });

  it("is null for no source and for a source that is not a run review", () => {
    expect(sourceLine(null, "feat-x")).toBeNull();
    expect(sourceLine("review 2026-11-06", "feat-x")).toBeNull();
  });
});

describe("runOf and shortRun", () => {
  it.each([
    ["REVIEW-PLAN-first.md#open-findings (build, 1a2b3c4d5e6f)", "REVIEW-PLAN-first"],
    ["REVIEW-DONE-PLAN-first.md#open-questions (build, 1a2b3c4d5e6f)", "REVIEW-DONE-PLAN-first"],
    ["review 2026-11-06", null],
    [null, null],
  ])("reads the source %s as the run %s", (source, run) => {
    expect(runOf(source)).toBe(run);
  });

  it.each([
    ["REVIEW-PLAN-demo-03-summaries", "03-summaries"],
    ["REVIEW-PLAN-first", "first"],
    ["REVIEW-DONE-PLAN-first", "first"],
    ["REVIEW-demo-x", "x"],
  ])("shortens %s to %s", (run, short) => {
    expect(shortRun(run, "demo")).toBe(short);
  });
});

describe("what a ledger change sends", () => {
  it("makes a drop reason one trimmed line of at most 200 characters, empty for none", () => {
    expect(dropReason("  duplicate \n")).toBe("duplicate");
    expect(dropReason("two\nlines\u0007 here")).toBe("two lines here");
    expect(dropReason(" \t \u0000\n")).toBe("");
    expect(dropReason("x".repeat(250))).toBe("x".repeat(200));
  });

  it("keeps the ledger under the feature's plans folder", () => {
    expect(ledgerPath("demo")).toBe("doc/plans/demo/findings.md");
  });
});
