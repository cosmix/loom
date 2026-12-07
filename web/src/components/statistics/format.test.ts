import { describe, expect, it } from "vitest";

import { runsText } from "@/lib/statistics/labels";
import type { StatsView } from "@/lib/statistics/view";

import {
  formatDelta,
  formatShare,
  formatValue,
  measureDelta,
  measureText,
  nothingPriced,
  selectionText,
} from "./format";

/// `used` names the selection's models; by default they are the unpriced ones.
function priced(unit: string, unpriced: string[], value: number, used = unpriced): StatsView {
  const models = used.map((model) => ({ model }));
  return { unit, unpriced, models, kpis: { value: { current: value } } } as unknown as StatsView;
}

describe("statistics formats", () => {
  it("writes the measure by unit, with a dash for no figure", () => {
    expect(formatValue("tokens", 12_345)).toBe("12.3k");
    expect(formatValue("weighted", 2_500_000)).toBe("2.50M");
    expect(formatValue("cost", 4.5)).toBe("$4.50");
    expect(formatValue("cost", 250.4)).toBe("$250");
    expect(formatValue("cost", 12_345.6)).toBe("$12,346");
    expect(formatValue("cost", null)).toBe("—");
  });

  it("writes a share as a whole percent", () => {
    expect(formatShare(0.424)).toBe("42%");
    expect(formatShare(0)).toBe("0%");
    expect(formatShare(null)).toBe("—");
  });

  it("compares relatively or in points, and gives no figure without a base", () => {
    expect(formatDelta({ current: 150, previous: 100 }, "relative")).toEqual({
      text: "50%",
      direction: "up",
    });
    expect(formatDelta({ current: 0.1, previous: 0.125 }, "points")).toEqual({
      text: "2.5 pts",
      direction: "down",
    });
    expect(formatDelta({ current: 1002, previous: 1000 }, "relative")?.direction).toBe("flat");
    expect(formatDelta({ current: 5, previous: null }, "relative")).toBeNull();
    expect(formatDelta({ current: 5, previous: 0 }, "relative")).toBeNull();
    expect(formatDelta({ current: 0.05, previous: 0 }, "points")?.direction).toBe("up");
  });

  it("joins unbroken runs of set flags", () => {
    const flags = [true, true, false, true, false, true];
    expect(runsText(flags, (a, b) => (a === b ? `${a}` : `${a}-${b}`))).toBe("0-1, 3, 5");
  });

  it("calls a cost unpriced only while nothing at all has a rate", () => {
    expect(nothingPriced(priced("cost", ["m"], 0))).toBe(true);
    expect(nothingPriced(priced("cost", ["m"], 3))).toBe(false);
    expect(nothingPriced(priced("cost", [], 0))).toBe(false);
    expect(nothingPriced(priced("tokens", ["m"], 0))).toBe(false);
  });

  it("shows a dash, not zero dollars, while nothing in the selection has a rate", () => {
    expect(measureText(priced("cost", ["m"], 0))(0)).toBe("—");
    expect(measureText(priced("cost", ["m"], 5))(5)).toBe("$5.00");
  });

  it("keeps a zero total when only usage outside the selection has no rate", () => {
    const view = priced("cost", ["outside"], 0, ["m"]);

    expect(nothingPriced(view)).toBe(false);
    expect(selectionText(view)(0)).toBe("$0.00");
    expect(measureText(view)(0)).toBe("—");
  });

  it("gives no change from a zero that may be unrated usage", () => {
    const zero = { current: 0, previous: 0 };

    expect(measureDelta(priced("cost", ["before"], 0, []), zero)).toBeNull();
    expect(measureDelta(priced("cost", [], 0), zero)?.direction).toBe("flat");
    expect(measureDelta(priced("tokens", [], 0), zero)?.direction).toBe("flat");
  });

  it("dashes a zero part of a cost only while some model has no rate", () => {
    expect(measureText(priced("cost", ["m"], 5))(0)).toBe("—");
    expect(measureText(priced("cost", [], 5))(0)).toBe("$0.00");
    expect(measureText(priced("tokens", ["m"], 5))(0)).toBe("0");
    expect(measureText(priced("weighted", ["m"], 5))(0)).toBe("0");
  });
});
