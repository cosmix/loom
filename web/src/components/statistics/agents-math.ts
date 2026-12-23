import { clockHm, formatSpan } from "@/components/plan-overview/plan-math";
import type { AgentSplit, ConcurrencyLevel, ConcurrencyStep } from "@/lib/statistics/concurrency";
import { dayOf } from "@/lib/statistics/days";
import { bucketLabel, dayLabel, plural } from "@/lib/statistics/labels";
import { ticks, type Tick } from "@/lib/statistics/quota-axis";
import type { StatsView } from "@/lib/statistics/view";

/// What the agents section derives from `view.concurrency`: the kinds drawn, the level ranges,
/// the axes and the wording of one reading.

export type AgentKind = keyof AgentSplit;

/// The kinds in stacking order, the first on the axis. `one` and `many` follow a count.
export const AGENT_KINDS: readonly { key: AgentKind; label: string; one: string; many: string }[] =
  [
    { key: "main", label: "Main agents", one: "main", many: "main" },
    { key: "subagent", label: "Claude workers", one: "claude", many: "claude" },
    { key: "codex", label: "Codex workers", one: "codex", many: "codex" },
    { key: "agy", label: "Agy workers", one: "agy", many: "agy" },
  ];

/// The kinds with an agent anywhere in the window. A lane leaves the other lane's kinds at
/// zero, so they drop out of the chart, the legend and every sentence.
export function kindsPresent(steps: readonly ConcurrencyStep[]): AgentKind[] {
  return AGENT_KINDS.filter(({ key }) => steps.some((step) => step.mean[key] > 0)).map(
    ({ key }) => key,
  );
}

/// "Main agents, claude workers and codex workers".
export function kindsText(kinds: readonly AgentKind[]): string {
  const names = AGENT_KINDS.filter(({ key }) => kinds.includes(key)).map(({ label }, index) =>
    index === 0 ? label : label.toLowerCase(),
  );
  if (names.length < 2) return names.join("");
  return `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
}

/// "3 main, 6 claude, 5 codex": the kinds with an agent, in stacking order. Empty when
/// fewer than two kinds are drawn, since the total already says it.
export function splitText(count: AgentSplit, kinds: readonly AgentKind[]): string {
  if (kinds.length < 2) return "";
  return AGENT_KINDS.filter(({ key }) => count[key] > 0)
    .map(({ key, one, many }) => `${count[key]} ${count[key] === 1 ? one : many}`)
    .join(", ");
}

/// A run of concurrency levels and the time spent inside it.
export interface LevelRange {
  from: number;
  to: number;
  secs: number;
}

/// Most rows the time-at-each-level list shows.
const MAX_RANGES = 6;

/// The levels from 1 to the highest reached, in at most six ranges of one width, so the bars
/// compare like for like; the last range stops at the highest level. A level that never
/// occurred counts no time.
export function levelRanges(levels: readonly ConcurrencyLevel[]): LevelRange[] {
  const top = levels.reduce((most, level) => Math.max(most, level.agents), 0);
  if (top === 0) return [];
  const width = Math.ceil(top / MAX_RANGES);
  const ranges = Array.from({ length: Math.ceil(top / width) }, (_, index) => ({
    from: index * width + 1,
    to: Math.min(top, (index + 1) * width),
    secs: 0,
  }));
  for (const { agents, secs } of levels) ranges[Math.floor((agents - 1) / width)].secs += secs;
  return ranges;
}

/// "4", "1 or 2", "5 to 8".
export function rangeLabel({ from, to }: LevelRange): string {
  if (from === to) return String(from);
  return to === from + 1 ? `${from} or ${to}` : `${from} to ${to}`;
}

/// The high level of "with 7 or more": the start of the lowest range in the upper half of the
/// levels reached, and the time at or above it. It sits on a range boundary, so the figure is
/// the sum of the list's rows from there up. Null when the levels make one range.
export function highLevel(ranges: readonly LevelRange[]): { from: number; secs: number } | null {
  if (ranges.length < 2) return null;
  const top = ranges[ranges.length - 1].to;
  const start = ranges.findIndex((range) => range.from >= Math.max(2, top / 2));
  if (start < 0) return null;
  const secs = ranges.slice(start).reduce((sum, range) => sum + range.secs, 0);
  return { from: ranges[start].from, secs };
}

/// The count axis: gridlines at whole agents in steps of 1, 2 or 5 times a power of ten, at
/// most four of them, the last at or above `peak`.
export function agentAxis(peak: number): { top: number; ticks: number[] } {
  for (let power = 1; ; power *= 10) {
    for (const base of [1, 2, 5]) {
      const step = base * power;
      const count = Math.max(1, Math.ceil(peak / step));
      if (count > 4) continue;
      const marks = Array.from({ length: count }, (_, index) => (index + 1) * step);
      return { top: count * step, ticks: marks };
    }
  }
}

/// The index of the step holding the instant `at`; -1 when none does.
export function stepHolding(steps: readonly ConcurrencyStep[], at: number): number {
  return steps.findIndex((step) => at >= step.at && at < step.at + step.secs);
}

/// The index of the step under the point `fraction` of the way along the steps.
export function stepUnder(steps: readonly ConcurrencyStep[], fraction: number): number {
  const first = steps[0].at;
  const last = steps[steps.length - 1];
  const at = first + Math.min(1, Math.max(0, fraction)) * (last.at + last.secs - first);
  const index = stepHolding(steps, at);
  return index < 0 ? steps.length - 1 : index;
}

/// "5 minutes", "3 hours", "1 day"; any other length as a span ("21h 25m").
export function lengthText(secs: number): string {
  if (secs % 86400 === 0) return plural(secs / 86400, "day");
  if (secs % 3600 === 0) return plural(secs / 3600, "hour");
  if (secs % 60 === 0 && secs < 3600) return plural(secs / 60, "minute");
  return formatSpan(secs);
}

/// "Thu 4 Dec, 21:35", or the day alone for an instant at midnight on a daily axis.
export function whenText(at: number, stepSecs = 0): string {
  const date = new Date(at * 1000);
  const day = bucketLabel("day", dayOf(date), dayOf(date));
  const midnight = date.getHours() === 0 && date.getMinutes() === 0;
  return stepSecs >= 86400 && midnight ? day : `${day}, ${clockHm(date)}`;
}

/// One step read out: when it starts, how many agents its busiest moment had and their kinds.
/// A step of one cell has no busiest moment to name.
export function stepReading(
  step: ConcurrencyStep,
  kinds: readonly AgentKind[],
  scale: { stepSecs: number; cellSecs: number },
): { when: string; count: string; split: string } {
  const when = whenText(step.at, scale.stepSecs);
  if (step.peak.total === 0) return { when, count: "No agents working", split: "" };
  const count = plural(step.peak.total, "agent");
  return {
    when,
    count: scale.stepSecs > scale.cellSecs ? `${count} at the busiest` : count,
    split: splitText(step.peak, kinds),
  };
}

/// A window this short reads by the clock: a tick every 6 hours of one day, every 12 of two.
const CLOCK_AXIS_DAYS = 2;

/// Axis labels for the window: clock times within a day or two, else the days, weeks or
/// months the headroom chart labels the same window with.
export function timeTicks(window: StatsView["window"]): Tick[] {
  if (window.days > CLOCK_AXIS_DAYS) return ticks(window);
  const every = window.days <= 1 ? 6 : 12;
  const { from } = window;
  const out: Tick[] = [];
  for (let hour = 0; hour < window.days * 24; hour += every) {
    const date = new Date(from.getFullYear(), from.getMonth(), from.getDate(), hour);
    out.push({
      at: date.getTime() / 1000,
      label: date.getHours() === 0 ? dayLabel(date) : clockHm(date),
    });
  }
  return out;
}
