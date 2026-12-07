import { describe, expect, it } from "vitest";

import { dateOf, dayFromKey, dayOf, keyOf, mondayOf, weekdayOf } from "@/lib/statistics/days";

/// 2026-11-11, a Wednesday.
const WEDNESDAY = 20768;

/// Every day of 2026: whatever zone the tests run in, each of its daylight-saving changes
/// falls inside this stretch, some at midnight itself.
const YEAR_START = dayFromKey("2026-01-01");
const YEAR_DAYS = 365;

describe("day numbers", () => {
  it("count days from 1 January 1970 and name Monday as weekday 0", () => {
    expect(dayFromKey("1970-01-01")).toBe(0);
    expect(dayFromKey("2026-11-11")).toBe(WEDNESDAY);
    expect(weekdayOf(0)).toBe(3);
    expect(weekdayOf(WEDNESDAY)).toBe(2);
    expect(weekdayOf(-1)).toBe(2);
    expect(mondayOf(WEDNESDAY)).toBe(WEDNESDAY - 2);
  });

  it("dayOf reads the local calendar date at any hour of the day", () => {
    expect(dayOf(new Date(2026, 10, 11, 0, 0, 0))).toBe(WEDNESDAY);
    expect(dayOf(new Date(2026, 10, 11, 12))).toBe(WEDNESDAY);
    expect(dayOf(new Date(2026, 10, 11, 23, 59, 59))).toBe(WEDNESDAY);
    expect(dayOf(new Date(2026, 10, 12, 0, 0, 0))).toBe(WEDNESDAY + 1);
  });

  it("dateOf is local midnight and keyOf its YYYY-MM-DD key", () => {
    const date = dateOf(WEDNESDAY);
    expect([date.getFullYear(), date.getMonth(), date.getDate()]).toEqual([2026, 10, 11]);
    expect([date.getHours(), date.getMinutes(), date.getSeconds()]).toEqual([0, 0, 0]);
    expect(keyOf(WEDNESDAY)).toBe("2026-11-11");
    expect(dayFromKey(keyOf(WEDNESDAY))).toBe(WEDNESDAY);
  });

  it("step by one day, agree with the local weekday and round trip across every daylight-saving change", () => {
    for (let offset = 0; offset < YEAR_DAYS; offset++) {
      const day = YEAR_START + offset;
      const date = dateOf(day);
      expect(dayOf(date), `dayOf ${keyOf(day)}`).toBe(day);
      expect(weekdayOf(day), `weekday ${keyOf(day)}`).toBe((date.getDay() + 6) % 7);
      expect(dayFromKey(keyOf(day)), `key ${keyOf(day)}`).toBe(day);
      // A shifted clock reads the same calendar day an hour either side of noon.
      expect(dayOf(new Date(date.getFullYear(), date.getMonth(), date.getDate(), 12))).toBe(day);
    }
    expect(YEAR_START + YEAR_DAYS).toBe(dayFromKey("2027-01-01"));
  });
});
