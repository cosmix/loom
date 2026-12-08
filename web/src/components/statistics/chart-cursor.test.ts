import { describe, expect, it } from "vitest";

import { cursorTarget } from "./chart-cursor";

describe("chart cursor keys", () => {
  it("steps by one mark with the arrows and stops at either end", () => {
    expect(cursorTarget("ArrowRight", 3, 10)).toBe(4);
    expect(cursorTarget("ArrowUp", 9, 10)).toBe(9);
    expect(cursorTarget("ArrowLeft", 3, 10)).toBe(2);
    expect(cursorTarget("ArrowDown", 0, 10)).toBe(0);
  });

  it("jumps ten marks with the page keys and to the ends with Home and End", () => {
    expect(cursorTarget("PageUp", 3, 40)).toBe(13);
    expect(cursorTarget("PageDown", 3, 40)).toBe(0);
    expect(cursorTarget("Home", 12, 40)).toBe(0);
    expect(cursorTarget("End", 12, 40)).toBe(39);
  });

  it("leaves every other key to the page", () => {
    expect(cursorTarget("Tab", 3, 10)).toBeNull();
    expect(cursorTarget("a", 3, 10)).toBeNull();
  });
});
