import { describe, expect, it } from "vitest";

import type { AgentCount, ConcurrencyStep } from "@/lib/statistics/concurrency";
import { at } from "@/lib/statistics/test-data";
import type { StatsView } from "@/lib/statistics/view";

import {
  agentAxis,
  highLevel,
  kindsPresent,
  kindsText,
  lengthText,
  levelRanges,
  rangeLabel,
  splitText,
  stepHolding,
  stepReading,
  stepUnder,
  timeTicks,
  whenText,
} from "./agents-math";

function count(main: number, subagent = 0, codex = 0, agy = 0): AgentCount {
  return { main, subagent, codex, agy, total: main + subagent + codex + agy };
}

/// A step of one hour from `start`, its peak also its mean.
function step(start: number, peak: AgentCount): ConcurrencyStep {
  return { at: start, secs: 3600, peak, mean: peak };
}

const levels = (pairs: [number, number][]) => pairs.map(([agents, secs]) => ({ agents, secs }));

describe("kinds of agent", () => {
  it("keeps the kinds with an agent anywhere, in stacking order", () => {
    const steps = [step(0, count(1)), step(3600, count(0, 0, 2))];

    expect(kindsPresent(steps)).toEqual(["main", "codex"]);
    expect(kindsPresent([step(0, count(0))])).toEqual([]);
  });

  it("names them as a sentence start", () => {
    expect(kindsText(["main", "subagent", "codex"])).toBe(
      "Main agents, claude workers and codex workers",
    );
    expect(kindsText(["main", "subagent"])).toBe("Main agents and claude workers");
    expect(kindsText(["codex"])).toBe("Codex workers");
  });

  it("splits a count by kind, and says nothing when one kind is drawn", () => {
    const all = ["main", "subagent", "codex"] as const;

    expect(splitText(count(3, 6, 5), all)).toBe("3 main, 6 claude, 5 codex");
    expect(splitText(count(1, 1, 0), all)).toBe("1 main, 1 claude");
    expect(splitText(count(0, 0, 4), ["codex"])).toBe("");
  });
});

describe("time at each level", () => {
  it("puts the levels in at most six ranges of one width", () => {
    const ranges = levelRanges(
      levels([
        [1, 600],
        [3, 300],
        [8, 900],
        [14, 300],
      ]),
    );

    expect(ranges.map(rangeLabel)).toEqual(["1 to 3", "4 to 6", "7 to 9", "10 to 12", "13 or 14"]);
    expect(ranges.map((range) => range.secs)).toEqual([900, 0, 900, 0, 300]);
  });

  it("gives each level its own row while they fit", () => {
    const ranges = levelRanges(
      levels([
        [1, 60],
        [4, 120],
      ]),
    );

    expect(ranges.map(rangeLabel)).toEqual(["1", "2", "3", "4"]);
    expect(ranges.map((range) => range.secs)).toEqual([60, 0, 0, 120]);
  });

  it("has no ranges when no agent worked", () => {
    expect(levelRanges([])).toEqual([]);
  });

  it("takes the upper half of the levels as the high level", () => {
    const ranges = levelRanges(
      levels([
        [1, 600],
        [8, 900],
        [14, 300],
      ]),
    );

    expect(highLevel(ranges)).toEqual({ from: 7, secs: 1200 });
  });

  it("never calls one agent a high level, and needs two ranges", () => {
    const two = levelRanges(
      levels([
        [1, 600],
        [2, 300],
      ]),
    );

    expect(highLevel(two)).toEqual({ from: 2, secs: 300 });
    expect(highLevel(levelRanges(levels([[1, 600]])))).toBeNull();
  });
});

describe("agents chart axes", () => {
  it("steps the count axis by 1, 2 or 5 times a power of ten, four gridlines at most", () => {
    expect(agentAxis(1)).toEqual({ top: 1, ticks: [1] });
    expect(agentAxis(4)).toEqual({ top: 4, ticks: [1, 2, 3, 4] });
    expect(agentAxis(7)).toEqual({ top: 8, ticks: [2, 4, 6, 8] });
    expect(agentAxis(14)).toEqual({ top: 15, ticks: [5, 10, 15] });
    expect(agentAxis(45)).toEqual({ top: 60, ticks: [20, 40, 60] });
  });

  it("labels one day by the clock and a long window by its days", () => {
    const day = { from: new Date(2026, 11, 7), to: new Date(2026, 11, 7), days: 1, preset: null };
    const month = {
      from: new Date(2026, 10, 9),
      to: new Date(2026, 11, 8),
      days: 30,
      preset: 30,
    } satisfies StatsView["window"];

    expect(timeTicks(day).map((tick) => tick.label)).toEqual(["Dec 7", "06:00", "12:00", "18:00"]);
    expect(timeTicks(day)[1].at).toBe(at(7, 6, 11));
    expect(timeTicks({ ...day, to: new Date(2026, 11, 8), days: 2 })).toHaveLength(4);
    expect(timeTicks(month).every((tick) => !tick.label.includes(":"))).toBe(true);
  });
});

describe("steps", () => {
  const steps = [step(at(7, 0), count(1)), step(at(7, 1), count(0)), step(at(7, 2), count(2, 3))];

  it("finds the step holding an instant", () => {
    expect(stepHolding(steps, at(7, 1) + 1800)).toBe(1);
    expect(stepHolding(steps, at(7, 3))).toBe(-1);
  });

  it("finds the step under a point along the plot, clamped to its ends", () => {
    expect(stepUnder(steps, 0)).toBe(0);
    expect(stepUnder(steps, 0.5)).toBe(1);
    expect(stepUnder(steps, 1)).toBe(2);
    expect(stepUnder(steps, 7)).toBe(2);
    expect(stepUnder(steps, -1)).toBe(0);
  });

  it("reads a step: when, how many, of which kinds", () => {
    const kinds = ["main", "subagent"] as const;

    expect(stepReading(steps[2], kinds, { stepSecs: 3600, cellSecs: 300 })).toEqual({
      when: "Sat, Nov 7, 02:00",
      count: "5 agents at the busiest",
      split: "2 main, 3 claude",
    });
    expect(stepReading(steps[0], kinds, { stepSecs: 300, cellSecs: 300 }).count).toBe("1 agent");
    expect(stepReading(steps[1], kinds, { stepSecs: 3600, cellSecs: 300 })).toEqual({
      when: "Sat, Nov 7, 01:00",
      count: "No agents working",
      split: "",
    });
  });
});

describe("agents wording", () => {
  it("names a length in whole units where it has one", () => {
    expect(lengthText(300)).toBe("5 minutes");
    expect(lengthText(3600)).toBe("1 hour");
    expect(lengthText(21600)).toBe("6 hours");
    expect(lengthText(86400)).toBe("1 day");
    expect(lengthText(5400)).toBe("1h 30m");
  });

  it("drops the clock from midnight on a daily axis only", () => {
    expect(whenText(at(6, 23, 11) + 2400)).toBe("Sun, Dec 6, 23:40");
    expect(whenText(at(6, 0, 11), 86400)).toBe("Sun, Dec 6");
    expect(whenText(at(6, 0, 11), 3600)).toBe("Sun, Dec 6, 00:00");
  });
});
