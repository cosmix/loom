import type { TokenFlow } from "@/api/schema";
import { lastValues, maxOf } from "@/lib/tokens";

/// The chart's buckets, the length of the backend's `plan.series`.
export const WORKING_BUCKETS = 60;
const DEFAULT_BUCKET_SECS = 30;

/// The agent kinds, bottom of the stack first. `slot` is the `--series-N` colour
/// each kind keeps in every theme.
export const AGENT_KINDS = [
  { key: "main", label: "Stage sessions", singular: "stage session", slot: 5 },
  { key: "subagent", label: "Claude", singular: "Claude worker", slot: 3 },
  { key: "codex", label: "Codex", singular: "Codex worker", slot: 1 },
  { key: "agy", label: "Agy", singular: "Agy worker", slot: 2 },
] as const;
export type AgentKey = (typeof AGENT_KINDS)[number]["key"];
export type AgentCounts = Record<AgentKey, number>;

/// One bucket: agents working per kind, their sum and how long before
/// `observed_at` the bucket ended.
export interface WorkingBar {
  counts: AgentCounts;
  total: number;
  secsAgo: number;
}

/// How long a bucket is: what the frame reports, else the 30 s default.
function bucketSecsOf(flow: TokenFlow): number {
  return flow.bucket_secs > 0 ? flow.bucket_secs : DEFAULT_BUCKET_SECS;
}

/// How long the chart's window is, from its bucket length and count.
export function workingWindowSecs(flow: TokenFlow): number {
  return bucketSecsOf(flow) * WORKING_BUCKETS;
}

/// The plan's 60 buckets, oldest first. A shorter series (a young plan) is
/// padded with zeros on the left, as the other charts do.
export function workingBars(flow: TokenFlow): WorkingBar[] {
  const bucketSecs = bucketSecsOf(flow);
  const { main, subagent, codex, agy } = flow.plan.working;
  const values = {
    main: lastValues(main, WORKING_BUCKETS),
    subagent: lastValues(subagent, WORKING_BUCKETS),
    codex: lastValues(codex, WORKING_BUCKETS),
    agy: lastValues(agy, WORKING_BUCKETS),
  };
  return Array.from({ length: WORKING_BUCKETS }, (_, index) => {
    const counts = {
      main: values.main[index] ?? 0,
      subagent: values.subagent[index] ?? 0,
      codex: values.codex[index] ?? 0,
      agy: values.agy[index] ?? 0,
    };
    return {
      counts,
      total: counts.main + counts.subagent + counts.codex + counts.agy,
      secsAgo: (WORKING_BUCKETS - 1 - index) * bucketSecs,
    };
  });
}

/// The newest bucket: the agents working now.
export function workingNow(bars: readonly WorkingBar[]): WorkingBar {
  return (
    bars[bars.length - 1] ?? {
      counts: { main: 0, subagent: 0, codex: 0, agy: 0 },
      total: 0,
      secsAgo: 0,
    }
  );
}

/// The window's highest total and its newest bucket at that height. `secsAgo` is
/// null when no agent worked in the window.
export function workingPeak(bars: readonly WorkingBar[]): { peak: number; secsAgo: number | null } {
  const peak = maxOf(bars.map((bar) => bar.total));
  if (peak === 0) return { peak, secsAgo: null };
  const newest = bars.findLast((bar) => bar.total === peak);
  return { peak, secsAgo: newest?.secsAgo ?? null };
}

const SPAN_UNITS = [
  { secs: 3600, axis: "h", short: "h", long: "hour" },
  { secs: 60, axis: "m", short: "min", long: "minute" },
  { secs: 1, axis: "s", short: "s", long: "second" },
] as const;

/// `secs` in the largest unit that holds it whole, so a span never reads
/// longer or shorter than it is: 90 s stays "90 s", not "2 min". A length that
/// is not a whole number of seconds is rounded to one.
function spanParts(secs: number) {
  const unit = SPAN_UNITS.find(({ secs: size }) => secs % size === 0) ?? SPAN_UNITS[2];
  return { amount: Math.max(1, Math.round(secs / unit.secs)), unit };
}

/// A window's length as the panel header says it: "30 min", "90 s", "2 h".
export function spanText(secs: number): string {
  const { amount, unit } = spanParts(secs);
  return `${amount} ${unit.short}`;
}

/// A window's length in a sentence: "30 minutes", "90 seconds", "1 hour".
export function spanWords(secs: number): string {
  const { amount, unit } = spanParts(secs);
  return `${amount} ${unit.long}${amount === 1 ? "" : "s"}`;
}

/// The chart's time axis labels for a window of `secs`: its start, its middle
/// and now, e.g. "−30m", "−15m", "now". A middle that is not a whole minute is
/// given in seconds, so a 5 minute window reads "−5m", "−150s", "now".
export function axisLabels(secs: number): [string, string, string] {
  const label = (span: number) => {
    const { amount, unit } = spanParts(span);
    return `−${amount}${unit.axis}`;
  };
  return [label(secs), label(secs / 2), "now"];
}

/// How long ago, as the chart's time axis would say it.
export function agoText(secsAgo: number): string {
  if (secsAgo <= 0) return "now";
  if (secsAgo < 60) return `${secsAgo} s ago`;
  return `${Math.round(secsAgo / 60)} min ago`;
}

/// "3 Claude workers" or "1 stage session"; Codex workers pluralise by suffix.
export function countText(count: number, singular: string): string {
  return `${count} ${singular}${count === 1 ? "" : "s"}`;
}

/// Whole-agent y-axis ticks for a chart whose ceiling is `max`: zero, the
/// multiples of a 1-2-5 step that leave at most three intervals, and `max`
/// itself. A multiple too near `max` is dropped so two labels never collide.
export function agentTicks(max: number): number[] {
  const top = Math.max(1, Math.ceil(max));
  for (let power = 1; ; power *= 10) {
    for (const size of [1, 2, 5]) {
      if (top / (size * power) <= 3) return ticksAt(top, size * power);
    }
  }
}

function ticksAt(top: number, step: number): number[] {
  const ticks = [0];
  for (let tick = step; top - tick >= top * 0.25; tick += step) ticks.push(tick);
  ticks.push(top);
  return ticks;
}

/// Space between stacked segments, in plot units (the plot is 100 units tall).
export const SEGMENT_GAP = 1.5;
/// The least height a segment is drawn at, so one worker beside many stays visible.
export const MIN_SEGMENT = 2;

/// A segment of a bar, in plot units from the top of a 100-unit plot.
export interface Segment {
  key: AgentKey;
  slot: number;
  count: number;
  y: number;
  height: number;
}

/// The segments of one bar of `counts` on a plot whose ceiling is `max`
/// agents, bottom first. Every segment above the first gives up its bottom
/// edge to the gap, so the bar's top sits at its total. A segment under
/// [`MIN_SEGMENT`] is lifted to it, and the largest segment gives up the
/// difference, so the top still sits at the total. The largest segment cannot
/// give up more than it has: a bar whose total is under the sum of the minimum
/// heights and the gaps between them keeps every segment visible at the
/// minimum and is drawn taller than its total.
export function stackSegments(counts: AgentCounts, max: number): Segment[] {
  const parts = AGENT_KINDS.filter(({ key }) => counts[key] > 0).map(({ key, slot }, order) => ({
    key,
    slot,
    count: counts[key],
    y: 0,
    height: (counts[key] / max) * 100 - (order === 0 ? 0 : SEGMENT_GAP),
  }));
  const largest = parts.reduce<Segment | undefined>(
    (best, part) => (best && best.height >= part.height ? best : part),
    undefined,
  );
  let lifted = 0;
  for (const part of parts) {
    if (part.height < MIN_SEGMENT) {
      lifted += MIN_SEGMENT - part.height;
      part.height = MIN_SEGMENT;
    }
  }
  if (largest) largest.height = Math.max(MIN_SEGMENT, largest.height - lifted);
  let cursor = 100;
  parts.forEach((part, order) => {
    cursor -= order === 0 ? 0 : SEGMENT_GAP;
    part.y = cursor - part.height;
    cursor = part.y;
  });
  return parts;
}
