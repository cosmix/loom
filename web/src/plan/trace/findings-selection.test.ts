import { act, renderHook } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { BULK_MAX } from "./findings-actions";
import { useSelection } from "./findings-selection";

// The ticks of the Findings page: they follow the rows drawn now, in ledger order.

describe("useSelection", () => {
  it("lists the ticked findings in the order they are drawn", () => {
    const { result } = renderHook(() => useSelection(["F-1", "F-2", "F-3"]));
    act(() => result.current.set("F-3", true));
    act(() => result.current.set("F-1", true));
    expect(result.current.ids).toEqual(["F-1", "F-3"]);
    act(() => result.current.set("F-3", false));
    expect(result.current.ids).toEqual(["F-1"]);
    expect(result.current.has("F-1")).toBe(true);
    act(() => result.current.clear());
    expect(result.current.ids).toEqual([]);
  });

  it("keeps set and clear across ticks, so rows that hold them are not redrawn", () => {
    const { result } = renderHook(() => useSelection(["F-1", "F-2"]));
    const { set, clear } = result.current;
    act(() => result.current.set("F-1", true));
    expect(result.current.set).toBe(set);
    expect(result.current.clear).toBe(clear);
  });

  it("forgets a tick for a row that left, so it is not ticked when it returns", () => {
    let drawn = ["F-1", "F-2"];
    const { result, rerender } = renderHook(() => useSelection(drawn));
    act(() => result.current.set("F-1", true));
    act(() => result.current.set("F-2", true));
    drawn = ["F-2"];
    rerender();
    expect(result.current.ids).toEqual(["F-2"]);
    drawn = ["F-1", "F-2"];
    rerender();
    expect(result.current.has("F-1")).toBe(false);
    expect(result.current.ids).toEqual(["F-2"]);
  });

  it("says when more are ticked than one request takes", () => {
    const many = Array.from({ length: BULK_MAX + 1 }, (_, index) => `F-${index}`);
    const { result } = renderHook(() => useSelection(many));
    act(() => many.slice(0, BULK_MAX).forEach((id) => result.current.set(id, true)));
    expect(result.current.tooMany).toBe(false);
    act(() => result.current.set(many[BULK_MAX]!, true));
    expect(result.current.tooMany).toBe(true);
  });
});
