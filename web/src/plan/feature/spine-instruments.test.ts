import { describe, expect, it } from "vitest";

import traceFixture from "@/plan/api/fixtures/trace.json";
import { traceViewSchema, type FindingState, type TraceView } from "@/plan/api/schema-trace";
import { ledgerEntry } from "@/plan/trace/entry-kit";

import { instrumentChild, instrumentOf } from "./spine-instruments";

const fixture = (): TraceView => traceViewSchema.parse(structuredClone(traceFixture));

/** The fixture trace with a ledger of its own: one entry per `[state, source]`, in file order. */
function ledger(...entries: [FindingState, string | null][]): TraceView {
  const trace = fixture();
  trace.findings = entries.map(([state, source], index) =>
    ledgerEntry({ id: `F-${index + 1}`, state, source }),
  );
  trace.finding_groups = [];
  return trace;
}

describe("the Findings instrument", () => {
  const first = "REVIEW-PLAN-demo-01-first.md#open-findings (build, 1a2b)";
  const second = "REVIEW-DONE-PLAN-demo-02-second.md#open-findings";

  it("counts the open and decided entries, and names who filed them, newest run first", () => {
    const trace = ledger(["open", first], ["dropped", null], ["open", second]);
    expect(instrumentOf("findings", "demo", trace)).toEqual({
      id: "findings",
      reading: {
        open: 2,
        decided: 1,
        sources: [{ run: "02-second" }, { run: "01-first" }, { run: null }],
      },
    });
  });

  it.each(["planned", "done", "dropped", "closed", "duplicate"] as const)(
    "counts a %s entry as decided, whatever its own status says",
    (state) => {
      const trace = ledger(["open", first], [state, first]);
      expect(instrumentOf("findings", "demo", trace).reading).toMatchObject({
        open: 1,
        decided: 1,
      });
    },
  );

  it("reads an empty ledger as nothing open, nothing decided and no source", () => {
    expect(instrumentOf("findings", "demo", ledger()).reading).toEqual({
      open: 0,
      decided: 0,
      sources: [],
    });
  });

  it("reads nothing before the trace loads", () => {
    expect(instrumentOf("findings", "demo", null)).toEqual({ id: "findings", reading: null });
  });
});

describe("the Coverage instrument", () => {
  it("counts the written sections' headings, one dot per heading grouped by section", () => {
    const trace = fixture();
    // Sections 01 and 02 carry two headings each, all covered; 03 is a stub with none.
    expect(instrumentOf("coverage", "demo", trace)).toEqual({
      id: "coverage",
      reading: {
        covered: 4,
        total: 4,
        sections: [
          { number: "01", headings: [true, true] },
          { number: "02", headings: [true, true] },
        ],
        gaps: [],
      },
    });
  });

  it("hollows the dot of a heading nothing covers and names its section as a gap", () => {
    const trace = fixture();
    trace.headings[0]!.covered_by = [];
    trace.headings[3]!.covered_by = [];
    expect(instrumentOf("coverage", "demo", trace).reading).toEqual({
      covered: 2,
      total: 4,
      sections: [
        { number: "01", headings: [false, true] },
        { number: "02", headings: [true, false] },
      ],
      gaps: ["01", "02"],
    });
  });

  it("draws no group for a written section with no heading yet", () => {
    const trace = fixture();
    const third = trace.documents.find((doc) => doc.path.endsWith("section_03.md"))!;
    third.progress = "written";
    expect(instrumentOf("coverage", "demo", trace).reading).toMatchObject({
      total: 4,
      sections: [{ number: "01" }, { number: "02" }],
    });
  });

  it("reads a zero total and no section for a trace with no written section", () => {
    const trace = fixture();
    for (const doc of trace.documents) if (doc.role === "section") doc.progress = "stub";
    expect(instrumentOf("coverage", "demo", trace).reading).toEqual({
      covered: 0,
      total: 0,
      sections: [],
      gaps: [],
    });
  });

  it("reads nothing before the trace loads", () => {
    expect(instrumentOf("coverage", "demo", null)).toEqual({ id: "coverage", reading: null });
  });
});

it("an instrument's child is a plain, linked, glyphless child named for its page", () => {
  expect(instrumentChild("coverage", "atlas", null)).toEqual({
    key: "coverage",
    to: "/f/atlas/coverage",
    name: "Coverage",
    style: "plain",
    number: null,
    title: null,
    note: null,
    pressure: null,
    glyph: null,
    instrument: { id: "coverage", reading: null },
  });
  expect(instrumentChild("findings", "atlas", null).to).toBe("/f/atlas/findings");
});
