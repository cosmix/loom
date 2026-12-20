import type { Lane as ProviderLane } from "@/api/token-schema";

/// The statistics page's selection as it sits in the URL. Every value is read back
/// defensively: the address bar is user input.
export type Range = 7 | 30 | 90 | 365 | "all";
export type Bucket = "day" | "week" | "month";
export type Unit = "tokens" | "weighted" | "cost";
export type Lane = "all" | ProviderLane;
export type SortKey =
  | "finished"
  | "name"
  | "project"
  | "share"
  | "hours"
  | "agent"
  | "parallel"
  | "value"
  | "cacheHit";

export interface StatsParams {
  /// The preset; used when `from` and `to` are null.
  range: Range;
  /// First local calendar day, "YYYY-MM-DD", inclusive.
  from: string | null;
  /// Last local calendar day, inclusive; `from` and `to` are both set or both null.
  to: string | null;
  /// 0 is Monday; ascending; empty means every weekday.
  weekdays: readonly number[];
  /// Local hours 0 to 23; ascending; empty means every hour.
  hours: readonly number[];
  bucket: Bucket;
  unit: Unit;
  lane: Lane;
  /// Empty means every project.
  projects: readonly string[];
  compare: boolean;
  sort: SortKey;
  dir: "asc" | "desc";
  /// The plan whose breakdown is open.
  plan: string | null;
}

export const DEFAULT_PARAMS: StatsParams = {
  range: 30,
  from: null,
  to: null,
  weekdays: [],
  hours: [],
  bucket: "day",
  unit: "tokens",
  lane: "all",
  projects: [],
  compare: true,
  sort: "finished",
  dir: "desc",
  plan: null,
};

const RANGES: readonly Range[] = [7, 30, 90, 365, "all"];
const BUCKETS: readonly Bucket[] = ["day", "week", "month"];
const UNITS: readonly Unit[] = ["tokens", "weighted", "cost"];
const LANES: readonly Lane[] = ["all", "claude", "codex", "agy"];
const SORTS: readonly SortKey[] = [
  "finished",
  "name",
  "project",
  "share",
  "hours",
  "agent",
  "parallel",
  "value",
  "cacheHit",
];
const DIRS = ["asc", "desc"] as const;
const PLAN_ID = /^[A-Za-z0-9_-]{1,128}$/;
const DAY = /^([1-9]\d{3})-(\d{2})-(\d{2})$/;
const RUN = /^(\d{1,2})(?:-(\d{1,2}))?$/;
const OWN_KEYS = [
  "range",
  "from",
  "to",
  "dow",
  "hours",
  "bucket",
  "unit",
  "lane",
  "project",
  "compare",
  "sort",
  "dir",
  "plan",
];

function oneOf<T extends string | number>(
  allowed: readonly T[],
  value: string | null,
  fallback: T,
): T {
  return allowed.find((item) => String(item) === value) ?? fallback;
}

/// `value` when it names a day the calendar has ("2026-02-30" does not).
function calendarDay(value: string | null): string | null {
  const match = value === null ? null : DAY.exec(value);
  if (!match) return null;
  const [year, month, day] = [Number(match[1]), Number(match[2]), Number(match[3])];
  const date = new Date(Date.UTC(year, month - 1, day));
  const real = date.getUTCMonth() === month - 1 && date.getUTCDate() === day;
  return real ? value : null;
}

/// "0-4", "0,2,4", "22-23,0-5" as ascending indexes below `size`. One malformed
/// part drops the whole list, and a list naming every index means "all": both `[]`.
function parseIndexes(value: string | null, size: number): number[] {
  if (value === null) return [];
  const found = new Set<number>();
  for (const part of value.split(",")) {
    const match = RUN.exec(part);
    if (!match) return [];
    const first = Number(match[1]);
    const last = match[2] === undefined ? first : Number(match[2]);
    if (first > last || last >= size) return [];
    for (let index = first; index <= last; index++) found.add(index);
  }
  return found.size === size ? [] : [...found].sort((a, b) => a - b);
}

/// Ascending indexes as comma-separated values and inclusive runs.
function writeIndexes(list: readonly number[]): string {
  const runs: string[] = [];
  let start = 0;
  for (let i = 1; i <= list.length; i++) {
    if (i < list.length && list[i] === list[i - 1] + 1) continue;
    runs.push(i - 1 === start ? `${list[start]}` : `${list[start]}-${list[i - 1]}`);
    start = i;
  }
  return runs.join(",");
}

function validProject(name: string): boolean {
  return name.length >= 1 && name.length <= 128 && !/\p{Cc}/u.test(name);
}

export function parseParams(search: URLSearchParams): StatsParams {
  const from = calendarDay(search.get("from"));
  const to = calendarDay(search.get("to"));
  const paired = from !== null && to !== null && from <= to;
  const plan = search.get("plan");
  return {
    range: oneOf(RANGES, search.get("range"), DEFAULT_PARAMS.range),
    from: paired ? from : null,
    to: paired ? to : null,
    weekdays: parseIndexes(search.get("dow"), 7),
    hours: parseIndexes(search.get("hours"), 24),
    bucket: oneOf(BUCKETS, search.get("bucket"), DEFAULT_PARAMS.bucket),
    unit: oneOf(UNITS, search.get("unit"), DEFAULT_PARAMS.unit),
    lane: oneOf(LANES, search.get("lane"), DEFAULT_PARAMS.lane),
    projects: [...new Set(search.getAll("project").filter(validProject))],
    compare: search.get("compare") !== "0",
    sort: oneOf(SORTS, search.get("sort"), DEFAULT_PARAMS.sort),
    dir: oneOf(DIRS, search.get("dir"), DEFAULT_PARAMS.dir),
    plan: plan !== null && PLAN_ID.test(plan) ? plan : null,
  };
}

/// Omits every key that equals its default and keeps every other key of `base`.
export function writeParams(params: StatsParams, base?: URLSearchParams): URLSearchParams {
  const out = new URLSearchParams(base);
  for (const key of OWN_KEYS) out.delete(key);
  const put = (key: string, value: string | null, fallback: string | null = null) => {
    if (value !== null && value !== fallback) out.append(key, value);
  };
  put("range", String(params.range), String(DEFAULT_PARAMS.range));
  put("from", params.to === null ? null : params.from);
  put("to", params.from === null ? null : params.to);
  put("dow", writeIndexes(params.weekdays), "");
  put("hours", writeIndexes(params.hours), "");
  put("bucket", params.bucket, DEFAULT_PARAMS.bucket);
  put("unit", params.unit, DEFAULT_PARAMS.unit);
  put("lane", params.lane, DEFAULT_PARAMS.lane);
  for (const project of params.projects) put("project", project);
  put("compare", params.compare ? null : "0");
  put("sort", params.sort, DEFAULT_PARAMS.sort);
  put("dir", params.dir, DEFAULT_PARAMS.dir);
  put("plan", params.plan);
  return out;
}

/// The local calendar day of `date` as "YYYY-MM-DD".
export function dayKey(date: Date): string {
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${date.getFullYear()}-${month}-${day}`;
}

/// Toggles one weekday or hour in an "empty means all" list of `size` indexes. A
/// result holding every index, or none, is `[]`.
export function toggleIndex(list: readonly number[], index: number, size: number): number[] {
  const chosen = new Set(list.length > 0 ? list : Array.from({ length: size }, (_, i) => i));
  if (!chosen.delete(index)) chosen.add(index);
  return chosen.size === size ? [] : [...chosen].sort((a, b) => a - b);
}

/// The bar size that keeps a window of `days` readable.
export function bucketFor(days: number): Bucket {
  if (days <= 45) return "day";
  return days <= 200 ? "week" : "month";
}
