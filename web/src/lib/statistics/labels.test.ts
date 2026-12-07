import { describe, expect, it } from "vitest";

import { dayFromKey } from "@/lib/statistics/days";
import {
  hourName,
  hourRuns,
  runsText,
  selectionLabel,
  WEEKDAY_NAMES,
  weekdayRuns,
} from "@/lib/statistics/labels";
import { filtersOf } from "@/lib/statistics/select";
import { DEFAULT_PARAMS } from "@/lib/statistics/params";

const hours = (a: number, b: number) => `${hourName(a)}–${hourName(b + 1)}`;
const days = (a: number, b: number) =>
  a === b ? WEEKDAY_NAMES[a] : `${WEEKDAY_NAMES[a]}–${WEEKDAY_NAMES[b]}`;
const flags = (size: number, on: number[]) =>
  Array.from({ length: size }, (_, i) => on.includes(i));

describe("runsText", () => {
  it("names each run and joins them with commas", () => {
    expect(runsText(flags(24, [9, 10, 11, 14]), hours)).toBe("09:00–12:00, 14:00–15:00");
    expect(runsText(flags(7, [0, 1, 2, 3, 4]), days)).toBe("Mon–Fri");
  });

  it("keeps the runs of a track that is not a circle apart", () => {
    expect(runsText(flags(7, [4, 5, 6, 0]), days)).toBe("Mon, Fri–Sun");
  });

  it("reads a run through midnight as one run on a circle", () => {
    expect(hourRuns(flags(24, [21, 22, 23, 0, 1, 2, 3]))).toBe("21:00–04:00");
    expect(weekdayRuns(flags(7, [4, 5, 6, 0]))).toBe("Fri–Mon");
    expect(weekdayRuns(flags(7, [6, 0]))).toBe("Sun–Mon");
  });

  it("puts the run through midnight after the others, where it starts", () => {
    expect(weekdayRuns(flags(7, [0, 1, 3, 6]))).toBe("Thu, Sun–Tue");
  });

  it("leaves a run that only touches one end alone", () => {
    expect(hourRuns(flags(24, [0, 1, 2]))).toBe("00:00–03:00");
    expect(hourRuns(flags(24, [22, 23]))).toBe("22:00–00:00");
    expect(weekdayRuns(flags(7, [0]))).toBe("Mon");
  });
});

describe("selectionLabel", () => {
  it("names wrapped weekdays and hours once", () => {
    const params = { ...DEFAULT_PARAMS, weekdays: [0, 4, 5, 6], hours: [0, 1, 2, 3, 21, 22, 23] };
    const day = dayFromKey("2026-11-05");

    const label = selectionLabel({ from: day, to: day }, filtersOf(params));

    expect(label).toContain("· Fri–Mon · 21:00–04:00");
  });
});
