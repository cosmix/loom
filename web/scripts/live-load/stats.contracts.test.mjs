import { describe, expect, it } from "vitest";
import { percentile, verdict } from "./stats.mjs";

// Interleaves the slow samples among the fast ones so an implementation that
// forgets to sort reads the wrong rank.
function samples(fastCount, slowCount) {
  const out = [];
  let fast = fastCount;
  let slow = slowCount;
  while (fast > 0 || slow > 0) {
    if (slow > 0 && (fast === 0 || out.length % 10 === 3)) {
      out.push(400);
      slow -= 1;
    } else {
      out.push(50);
      fast -= 1;
    }
  }
  return out;
}

describe("live load stats", () => {
  it("verdict fails on the 95th percentile, not the mean", () => {
    // 90 at 50 ms and 10 at 400 ms: mean 85 ms, median 50 ms, p95 400 ms.
    const late = samples(90, 10);
    expect(late).toHaveLength(100);
    expect(percentile(late, 95)).toBe(400);
    const failed = verdict({ samples: samples(90, 10), threshold_ms: 200 });
    expect(failed.p95).toBe(400);
    expect(failed.pass).toBe(false);

    // 96 at 50 ms and 4 at 400 ms: p95 50 ms, under the threshold.
    const onTime = samples(96, 4);
    expect(onTime).toHaveLength(100);
    expect(percentile(onTime, 95)).toBe(50);
    const passed = verdict({ samples: samples(96, 4), threshold_ms: 200 });
    expect(passed.p95).toBe(50);
    expect(passed.pass).toBe(true);
  });
});
