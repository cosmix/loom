import { describe, expect, it } from "vitest";

import {
  bucketFor,
  dayKey,
  DEFAULT_PARAMS,
  parseParams,
  toggleIndex,
  writeParams,
  type StatsParams,
} from "@/lib/statistics/params";

const chosen: StatsParams = {
  range: 90,
  from: "2026-11-01",
  to: "2026-11-09",
  weekdays: [0, 2, 3, 4],
  hours: [0, 1, 2, 22, 23],
  bucket: "week",
  unit: "cost",
  lane: "codex",
  projects: ["alpha", "beta"],
  compare: false,
  sort: "cacheHit",
  dir: "asc",
  plan: "20261103T220000Z-alpha-91be",
};

const parse = (query: string) => parseParams(new URLSearchParams(query));

describe("writeParams", () => {
  it("round-trips a selection through the address bar", () => {
    const query = writeParams(chosen);

    expect(query.get("dow")).toBe("0,2-4");
    expect(query.get("hours")).toBe("0-2,22-23");
    expect(parseParams(new URLSearchParams(query.toString()))).toEqual(chosen);
  });

  it("omits every default and keeps the keys it does not own", () => {
    const base = new URLSearchParams("settings=open&range=7&project=old&dow=1");

    expect(writeParams(DEFAULT_PARAMS, base).toString()).toBe("settings=open");
  });
});

describe("parseParams", () => {
  it.each([
    "from=2026-11-01",
    "from=2026-11-09&to=2026-11-01",
    "from=2026-02-30&to=2026-03-02",
    "from=2026-1-1&to=2026-11-01",
    "dow=1,,2",
    "dow=4-1",
    "dow=0-7",
    "hours=24",
    "hours=1,x",
    "range=14",
    "lane=gemini",
    "compare=yes",
    "plan=..%2Fetc",
    `project=${"a".repeat(129)}`,
    "project=a%0Ab",
    "project=",
  ])("falls back to the defaults for %s", (query) => {
    expect(parse(query)).toEqual(DEFAULT_PARAMS);
  });

  it("reads a list naming every index as no filter, sorted and without repeats", () => {
    expect(parse("dow=0-6").weekdays).toEqual([]);
    expect(parse("dow=3,1,1-2").weekdays).toEqual([1, 2, 3]);
  });
});

describe("toggleIndex", () => {
  it("leaves out one index of an unfiltered list", () => {
    expect(toggleIndex([], 2, 7)).toEqual([0, 1, 3, 4, 5, 6]);
  });

  it("clears the filter when the toggle would select every index or none", () => {
    expect(toggleIndex([0, 1, 3, 4, 5, 6], 2, 7)).toEqual([]);
    expect(toggleIndex([4], 4, 7)).toEqual([]);
  });

  it("adds an index in order", () => {
    expect(toggleIndex([4], 1, 7)).toEqual([1, 4]);
  });
});

describe("dayKey and bucketFor", () => {
  it("names the local day, not the UTC one", () => {
    expect(dayKey(new Date(2026, 0, 5, 23, 59))).toBe("2026-01-05");
    expect(dayKey(new Date(2026, 0, 6, 0, 0))).toBe("2026-01-06");
  });

  it("widens the bar as the window grows", () => {
    expect([45, 46, 200, 201].map(bucketFor)).toEqual(["day", "week", "week", "month"]);
  });
});
