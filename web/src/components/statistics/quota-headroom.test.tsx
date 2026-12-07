import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { at, stats, viewOf } from "@/lib/statistics/test-data";
import type { StatsView } from "@/lib/statistics/view";

import { QuotaHeadroom } from "./quota-headroom";

afterEach(cleanup);

const point = (day: number, usedPercent: number, reset = false) => ({
  at: at(day, 12),
  usedPercent,
  reset,
});

function series(provider: string, points: StatsView["quota"][number]["points"]) {
  return { provider, plan: null, points, medianPeak: 71.4, tightWindows: 1, latest: 12.6 };
}

function view(quota: StatsView["quota"]): StatsView {
  return { ...viewOf(stats([])), quota };
}

describe("QuotaHeadroom", () => {
  it("draws one chart per provider with its figures", () => {
    const points = [point(10, 20), point(11, 40)];
    render(<QuotaHeadroom view={view([series("claude", points), series("codex", points)])} />);

    expect(screen.getAllByRole("img").map((img) => img.getAttribute("aria-label"))).toEqual([
      "Claude seven-day quota used over the selected dates: 2 readings, 0 resets, latest 13%",
      "Codex seven-day quota used over the selected dates: 2 readings, 0 resets, latest 13%",
    ]);
    expect(screen.getAllByText("71%")).toHaveLength(2);
  });

  it("breaks the line at a reset", () => {
    const points = [point(10, 40), point(11, 90), point(12, 5, true), point(13, 12)];
    render(<QuotaHeadroom view={view([series("claude", points)])} />);

    const paths = screen.getByRole("img").querySelectorAll("path");
    expect(paths).toHaveLength(2);
    // The second run starts at its own level (5% used is 95 units down), not at the old peak.
    expect(paths[1].getAttribute("d")).toMatch(/^M[\d.]+ 95\.0 L[\d.]+ 88\.0$/);
  });

  it("notes a provider with fewer than two readings", () => {
    render(<QuotaHeadroom view={view([series("codex", [point(10, 40)])])} />);

    expect(screen.getByText("Fewer than two Codex readings in the selected dates.")).toBeTruthy();
    expect(screen.queryByRole("img")).toBeNull();
  });
});
