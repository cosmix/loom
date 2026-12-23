import { describe, expect, it } from "vitest";

import type { TokenFlow } from "@/api/schema";
import {
  agentTicks,
  agoText,
  axisLabels,
  countText,
  MIN_SEGMENT,
  SEGMENT_GAP,
  spanText,
  spanWords,
  stackSegments,
  workingBars,
  workingNow,
  workingPeak,
  workingWindowSecs,
} from "@/lib/agents-working";

/// A flow carrying only what the helpers read.
function flowOf(
  working: { main: number[]; subagent: number[]; codex: number[]; agy: number[] },
  bucketSecs = 30,
): TokenFlow {
  return { bucket_secs: bucketSecs, plan: { working } } as unknown as TokenFlow;
}

const zeros = () => Array<number>(60).fill(0);

describe("workingBars", () => {
  it("stacks the three kinds per bucket, oldest first, and times each bucket back from now", () => {
    const main = zeros();
    const subagent = zeros();
    const codex = zeros();
    main[58] = 1;
    main[59] = 1;
    subagent[59] = 3;
    codex[0] = 2;

    const bars = workingBars(flowOf({ main, subagent, codex, agy: zeros() }));

    expect(bars).toHaveLength(60);
    expect(bars[0]).toEqual({
      counts: { main: 0, subagent: 0, codex: 2, agy: 0 },
      total: 2,
      secsAgo: 1770,
    });
    expect(bars[59]).toEqual({
      counts: { main: 1, subagent: 3, codex: 0, agy: 0 },
      total: 4,
      secsAgo: 0,
    });
    expect(bars[58]?.secsAgo).toBe(30);
  });

  it("pads a young plan's short series with zeros on the left", () => {
    const bars = workingBars(
      flowOf({ main: [1, 2], subagent: [0, 1], codex: [0, 0], agy: [0, 0] }),
    );

    expect(bars).toHaveLength(60);
    expect(bars.slice(0, 58).every((bar) => bar.total === 0)).toBe(true);
    expect(bars.slice(58).map((bar) => bar.total)).toEqual([1, 3]);
  });

  it("falls back to 30 s buckets when the frame reports none", () => {
    const bars = workingBars(
      flowOf({ main: zeros(), subagent: zeros(), codex: zeros(), agy: zeros() }, 0),
    );

    expect(bars[58]?.secsAgo).toBe(30);
  });
});

describe("workingNow and workingPeak", () => {
  const main = zeros();
  main[10] = 5;
  main[40] = 5;
  main[59] = 2;
  const bars = workingBars(flowOf({ main, subagent: zeros(), codex: zeros(), agy: zeros() }));

  it("takes the newest bucket as the count now", () => {
    expect(workingNow(bars).total).toBe(2);
    expect(workingNow(bars).counts.main).toBe(2);
  });

  it("reports the peak and the newest bucket that reached it", () => {
    expect(workingPeak(bars)).toEqual({ peak: 5, secsAgo: (59 - 40) * 30 });
  });

  it("has no peak time when nothing worked", () => {
    const idle = workingBars(
      flowOf({ main: zeros(), subagent: zeros(), codex: zeros(), agy: zeros() }),
    );

    expect(workingPeak(idle)).toEqual({ peak: 0, secsAgo: null });
    expect(workingNow(idle).total).toBe(0);
  });
});

describe("agentTicks", () => {
  it("labels every whole agent on a small chart", () => {
    expect(agentTicks(1)).toEqual([0, 1]);
    expect(agentTicks(0)).toEqual([0, 1]);
    expect(agentTicks(3)).toEqual([0, 1, 2, 3]);
  });

  it("steps by 1, 2 or 5 times a power of ten and ends on the ceiling", () => {
    expect(agentTicks(4)).toEqual([0, 2, 4]);
    expect(agentTicks(9)).toEqual([0, 5, 9]);
    expect(agentTicks(12)).toEqual([0, 5, 12]);
    expect(agentTicks(30)).toEqual([0, 10, 20, 30]);
  });

  it("only returns whole numbers", () => {
    for (let max = 0; max <= 200; max += 1) {
      expect(agentTicks(max).every(Number.isInteger)).toBe(true);
    }
  });
});

describe("text helpers", () => {
  it("says how long ago a bucket ended", () => {
    expect(agoText(0)).toBe("now");
    expect(agoText(30)).toBe("30 s ago");
    expect(agoText(570)).toBe("10 min ago");
  });

  it("pluralises a count", () => {
    expect(countText(1, "Claude worker")).toBe("1 Claude worker");
    expect(countText(0, "Claude worker")).toBe("0 Claude workers");
  });
});

describe("the chart's window", () => {
  it("is the bucket length times the bars, 30 minutes at 30 s", () => {
    expect(workingWindowSecs(flowOf({ main: [], subagent: [], codex: [], agy: [] }))).toBe(1800);
    expect(workingWindowSecs(flowOf({ main: [], subagent: [], codex: [], agy: [] }, 5))).toBe(300);
    expect(workingWindowSecs(flowOf({ main: [], subagent: [], codex: [], agy: [] }, 0))).toBe(1800);
  });

  it("labels the axis and words the span for the window length", () => {
    expect(axisLabels(1800)).toEqual(["−30m", "−15m", "now"]);
    expect(axisLabels(300)).toEqual(["−5m", "−150s", "now"]);
    expect(axisLabels(540)).toEqual(["−9m", "−270s", "now"]);
    expect(axisLabels(360)).toEqual(["−6m", "−3m", "now"]);
    expect(axisLabels(3600)).toEqual(["−1h", "−30m", "now"]);
    expect(axisLabels(45)).toEqual(["−45s", "−23s", "now"]);
    expect(spanText(1800)).toBe("30 min");
    expect(spanText(7200)).toBe("2 h");
    expect(spanText(90)).toBe("90 s");
    expect(spanWords(90)).toBe("90 seconds");
    expect(spanWords(1800)).toBe("30 minutes");
    expect(spanWords(60)).toBe("1 minute");
    expect(spanWords(3600)).toBe("1 hour");
    expect(spanWords(45)).toBe("45 seconds");
  });
});

describe("stackSegments", () => {
  const counts = (main: number, subagent: number, codex: number, agy = 0) => ({
    main,
    subagent,
    codex,
    agy,
  });

  it("stacks the kinds bottom first with a gap, the top at the total", () => {
    const segments = stackSegments(counts(2, 3, 5), 10);

    expect(segments.map(({ key }) => key)).toEqual(["main", "subagent", "codex"]);
    expect(segments[0]).toMatchObject({ y: 80, height: 20 });
    expect(segments[1]?.y).toBeCloseTo(50, 9);
    expect(segments[1]?.height).toBeCloseTo(30 - SEGMENT_GAP, 9);
    expect(segments[2]?.y).toBeCloseTo(0, 9);
  });

  it("stacks an agy segment last, on its own slot", () => {
    const segments = stackSegments(counts(1, 0, 0, 2), 3);

    expect(segments.map(({ key, slot }) => [key, slot])).toEqual([
      ["main", 5],
      ["agy", 2],
    ]);
    expect(segments[1]?.y).toBeCloseTo(0, 9);
  });

  it("lifts a segment under the minimum and takes the space from the largest", () => {
    const segments = stackSegments(counts(1, 40, 1), 42);

    for (const segment of segments) expect(segment.height).toBeGreaterThanOrEqual(MIN_SEGMENT);
    const top = Math.min(...segments.map(({ y }) => y));
    expect(top).toBeCloseTo(0, 9);
    expect(segments[0]?.y).toBeCloseTo(100 - 100 / 42, 9);
    expect(segments[1]?.height).toBeLessThan((40 / 42) * 100 - SEGMENT_GAP);
  });

  it("draws a bar shorter than the minimum heights at the minimum, above its total", () => {
    const segments = stackSegments(counts(1, 1, 1), 40);

    for (const segment of segments) expect(segment.height).toBe(MIN_SEGMENT);
    const top = Math.min(...segments.map(({ y }) => y));
    expect(top).toBeCloseTo(100 - (3 * MIN_SEGMENT + 2 * SEGMENT_GAP), 9);
    expect(top).toBeLessThan(100 - (3 / 40) * 100);
  });

  it("has no segments for an empty bar", () => {
    expect(stackSegments(counts(0, 0, 0), 5)).toEqual([]);
  });
});
