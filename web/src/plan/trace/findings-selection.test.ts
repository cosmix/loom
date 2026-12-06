import { act, renderHook } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import traceFixture from "@/plan/api/fixtures/trace.json";
import type { TraceFinding, TraceView } from "@/plan/api/schema-trace";

import { BULK_MAX } from "./findings-actions";
import { boardLanes } from "./findings-model";
import { useSelection } from "./findings-selection";

// The ticks of the findings board: they follow the lanes drawn now, in board order, and only the
// lanes that wait on the reader count.

function entry(id: string, kind: "open" | "dismissed", check: "verified" | "unverified") {
  const [first] = (traceFixture as TraceView).findings;
  return {
    finding: { ...structuredClone(first!.finding), id, status: { kind, detail: null } },
    about: [],
    check: { kind: check, duplicate_of: null },
    changed: [],
  } satisfies TraceFinding;
}

const FINDINGS = [
  entry("F-1", "open", "verified"),
  entry("F-2", "open", "unverified"),
  entry("F-3", "dismissed", "verified"),
];

describe("useSelection", () => {
  it("lists the ticked findings in board order, To verify first", () => {
    const { result } = renderHook(() => useSelection(boardLanes(FINDINGS, false)));
    act(() => result.current.set(["F-1", "F-2"], true));
    expect(result.current.ids).toEqual(["F-2", "F-1"]);
    act(() => result.current.set(["F-2"], false));
    expect(result.current.ids).toEqual(["F-1"]);
    expect(result.current.has("F-1")).toBe(true);
  });

  it("counts only findings still in a lane that waits on the reader", () => {
    let findings = FINDINGS;
    const { result, rerender } = renderHook(() => useSelection(boardLanes(findings, false)));
    act(() => result.current.set(["F-1", "F-2", "F-3"], true));
    expect(result.current.ids).toEqual(["F-2", "F-1"]);
    findings = [entry("F-1", "dismissed", "verified"), FINDINGS[1]!, FINDINGS[2]!];
    rerender();
    expect(result.current.ids).toEqual(["F-2"]);
    act(() => result.current.clear());
    expect(result.current.ids).toEqual([]);
  });

  it("says when more are ticked than one request takes", () => {
    const many = Array.from({ length: BULK_MAX + 1 }, (_, index) =>
      entry(`F-${index}`, "open", "verified"),
    );
    const { result } = renderHook(() => useSelection(boardLanes(many, false)));
    act(() =>
      result.current.set(
        many.slice(0, BULK_MAX).map(({ finding }) => finding.id),
        true,
      ),
    );
    expect(result.current.tooMany).toBe(false);
    act(() => result.current.set([many[BULK_MAX]!.finding.id], true));
    expect(result.current.tooMany).toBe(true);
  });

  it("forgets a tick for a finding that left its lane, so it is not ticked when it returns", () => {
    let findings = [entry("F-1", "open", "verified"), entry("F-2", "open", "verified")];
    const { result, rerender } = renderHook(() => useSelection(boardLanes(findings, false)));
    act(() => result.current.set(["F-1", "F-2"], true));
    findings = [entry("F-1", "dismissed", "verified"), findings[1]!];
    rerender();
    expect(result.current.ids).toEqual(["F-2"]);
    findings = [entry("F-1", "open", "verified"), findings[1]!];
    rerender();
    expect(result.current.has("F-1")).toBe(false);
    expect(result.current.ids).toEqual(["F-2"]);
  });
});
