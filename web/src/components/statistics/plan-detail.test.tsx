import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { StatisticsError, type StatisticsClient } from "@/api/statistics";
import { sampleRecord } from "@/components/plan-overview/sample-record";

import { PlanDetail } from "./plan-detail";

afterEach(cleanup);

function mount(plan: StatisticsClient["plan"]) {
  const client: StatisticsClient = { load: () => new Promise(() => {}), plan };
  render(<PlanDetail id="plan-one" client={client} onClose={() => {}} />);
}

describe("PlanDetail", () => {
  it("renders the finished-plan sections of the loaded record", async () => {
    const plan = vi.fn(async () => sampleRecord);
    mount(plan);

    expect(screen.getByRole("status").textContent).toBe("Loading the plan record…");
    expect(await screen.findByRole("region", { name: "Timeline" })).toBeTruthy();
    expect(screen.getByRole("region", { name: "Models" })).toBeTruthy();
    expect(screen.getByRole("group", { name: "Totals" }).textContent).toContain("Gate time10m");
    expect(screen.getByRole("heading", { name: sampleRecord.plan_name })).toBeTruthy();
    expect(screen.getByText("plan-one")).toBeTruthy();
    expect(plan).toHaveBeenCalledWith("plan-one", expect.any(AbortSignal));
  });

  it("says a missing plan left the archive", async () => {
    mount(async () => {
      throw new StatisticsError(404, "statistics fetch failed: HTTP 404");
    });

    expect(await screen.findByText("This plan is no longer in the archive")).toBeTruthy();
  });

  it("retries a failed load", async () => {
    const plan = vi
      .fn<StatisticsClient["plan"]>()
      .mockRejectedValueOnce(new StatisticsError(500, "statistics fetch failed: HTTP 500"))
      .mockResolvedValue(sampleRecord);
    mount(plan);

    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("HTTP 500");
    expect(alert.textContent).not.toContain("no longer in the archive");
    fireEvent.click(screen.getByRole("button", { name: "Retry" }));

    expect(await screen.findByRole("region", { name: "Timeline" })).toBeTruthy();
    expect(plan).toHaveBeenCalledTimes(2);
  });
});
