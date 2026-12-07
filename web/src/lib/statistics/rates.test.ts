import { describe, expect, it } from "vitest";

import { parseRate, usageCost, type RateCard } from "@/lib/statistics/rates";
import { usage } from "@/lib/statistics/test-data";

const card: RateCard = {
  priced: { input: 2, cache_write: 4, cache_read: 0.5, output: 10 },
  broken: { input: 2, cache_write: Number.NaN, cache_read: 0.5, output: 10 },
  negative: { input: -1, cache_write: 4, cache_read: 0.5, output: 10 },
  huge: { input: 1e306, cache_write: 4, cache_read: 0.5, output: 10 },
};

const million = usage(1_000_000, 1_000_000, 1_000_000, 1_000_000);

describe("usageCost", () => {
  it("prices each kind per million tokens", () => {
    expect(usageCost("priced", million, card)).toBeCloseTo(16.5);
  });

  it.each(["absent", "broken", "negative", "huge", "constructor"])("has no cost for %s", (name) => {
    expect(usageCost(name, million, card)).toBeNull();
  });
});

describe("parseRate", () => {
  it("accepts zero and a decimal", () => {
    expect([parseRate("0"), parseRate(" 3.75 ")]).toEqual([0, 3.75]);
  });

  it("accepts the highest price a card holds", () => {
    expect(parseRate("1e9")).toBe(1e9);
  });

  it.each(["", "  ", "-1", "abc", "Infinity", "1e306", "1000000001"])("rejects %j", (text) => {
    expect(parseRate(text)).toBeNull();
  });
});
