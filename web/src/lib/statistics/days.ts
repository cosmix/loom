import { dayKey } from "@/lib/statistics/params";

/// A local calendar day as a whole number: the count of days from 1 January 1970
/// to its year, month and date. Numbers compare and step like dates without a
/// daylight-saving change ever shifting one, which adding 86,400 seconds to an
/// instant would.
export type Day = number;

const MS_PER_DAY = 86_400_000;

export function dayOf(date: Date): Day {
  return Date.UTC(date.getFullYear(), date.getMonth(), date.getDate()) / MS_PER_DAY;
}

/// Local midnight at the start of `day`.
export function dateOf(day: Day): Date {
  const utc = new Date(day * MS_PER_DAY);
  return new Date(utc.getUTCFullYear(), utc.getUTCMonth(), utc.getUTCDate());
}

export function keyOf(day: Day): string {
  return dayKey(dateOf(day));
}

/// The day a valid "YYYY-MM-DD" key names.
export function dayFromKey(key: string): Day {
  const [year, month, date] = key.split("-").map(Number);
  return Date.UTC(year, month - 1, date) / MS_PER_DAY;
}

/// 0 is Monday; 1 January 1970 was a Thursday.
export function weekdayOf(day: Day): number {
  return (((day + 3) % 7) + 7) % 7;
}

/// The Monday on or before `day`.
export function mondayOf(day: Day): Day {
  return day - weekdayOf(day);
}
