import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import type { StatsView } from "@/lib/statistics/view";

import { PhaseBreakdown } from "./phase-breakdown";

const secs = { contract: 600, executing: 4800, adjudication: 300, retry: 300, waiting: 1200 };

const view = {
  phases: [{ stageType: "integration-verify", secs }],
  phaseTotals: secs,
} as unknown as StatsView;

afterEach(cleanup);

describe("statistics phase breakdown", () => {
  it("names each stage type's bar with its seconds per phase", () => {
    render(<PhaseBreakdown view={view} />);

    expect(
      screen.getByRole("img", {
        name: "Integration verify stage time by phase: Executing 1h 20m, Contract writing 10m, Dispute and adjudication 5m, Retry 5m, Waiting or merging 20m",
      }),
    ).toBeTruthy();
    // Friction is of agent time (6000 s), the total includes waiting.
    expect(screen.getByText("2h 00m · 10% friction")).toBeTruthy();
  });

  it("gives each agent phase its share of agent time and leaves waiting out of it", () => {
    render(<PhaseBreakdown view={view} />);

    const items = within(screen.getByRole("list", { name: "Phases" })).getAllByRole("listitem");
    expect(items.map((item) => item.textContent)).toEqual([
      "Executing 80%",
      "Contract writing 10%",
      "Dispute and adjudication 5%",
      "Retry 5%",
      "Waiting or merging 20m, not agent time",
    ]);
  });
});
