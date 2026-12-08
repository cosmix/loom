import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { MemoryRouter } from "react-router";
import { afterEach, describe, expect, it, vi } from "vitest";

import { StatisticsError } from "@/api/statistics";
import { stats, viewOf } from "@/lib/statistics/test-data";
import type { StatsView } from "@/lib/statistics/view";

import { SkippedNotice, StatsEmpty, StatsError, StatsLoading } from "./states";

afterEach(cleanup);

const TOKENIZED = /Open the tokenized link loom printed when the dashboard started/;

function coverage(skipped: number, truncated: boolean): StatsView {
  const view = viewOf(stats([]));
  return { ...view, coverage: { ...view.coverage, skipped, truncated } };
}

describe("StatsError", () => {
  it("asks for the tokenized link on a 401", () => {
    render(<StatsError error={new StatisticsError(401, "no cookie")} onRetry={() => {}} />);

    expect(screen.getByText(TOKENIZED)).toBeTruthy();
  });

  it("leaves that sentence out of every other failure and retries", () => {
    const onRetry = vi.fn();
    render(<StatsError error={new StatisticsError(500, "boom")} onRetry={onRetry} />);

    expect(screen.getByRole("alert").textContent).toContain("(HTTP 500)");
    expect(screen.queryByText(TOKENIZED)).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(onRetry).toHaveBeenCalledOnce();
  });

  it("names the cause of a failure that carries no status", () => {
    render(<StatsError error={new Error("malformed statistics")} onRetry={() => {}} />);

    expect(screen.getByRole("alert").textContent).toContain("malformed statistics");
    expect(screen.queryByText(TOKENIZED)).toBeNull();
  });
});

describe("StatsEmpty and StatsLoading", () => {
  it("points an empty archive at the graph", () => {
    render(
      <MemoryRouter initialEntries={["/statistics"]}>
        <StatsEmpty />
      </MemoryRouter>,
    );

    expect(screen.getByRole("heading", { name: "No finished plans yet" })).toBeTruthy();
    expect(screen.getByRole("link", { name: "Open the graph" }).getAttribute("href")).toBe("/");
  });

  it("announces the read", () => {
    render(<StatsLoading />);

    expect(screen.getByRole("status").textContent).toBe("Reading the archive.");
  });

  it("marks the loading shell busy, hides decorative artwork, and names the archive stores", () => {
    const { container } = render(<StatsLoading />);

    expect(container.querySelector("[aria-busy='true']")).toBeTruthy();
    expect(screen.queryByRole("heading", { level: 2, name: "Statistics" })).toBeNull();
    const svg = container.querySelector("svg.st-loading-art");
    expect(svg?.getAttribute("aria-hidden")).toBe("true");
    expect(container.querySelector(".st-loading-preview")?.getAttribute("aria-hidden")).toBe(
      "true",
    );
    for (const store of ["Plans archive", "Quota history", "Planner upkeep"]) {
      expect(screen.getByText(store)).toBeTruthy();
    }
  });
});

describe("SkippedNotice", () => {
  it("renders nothing for a whole archive", () => {
    const { container } = render(<SkippedNotice view={coverage(0, false)} />);

    expect(container.textContent).toBe("");
  });

  it("counts skipped files and names the cap of a truncated archive", () => {
    const { container } = render(<SkippedNotice view={coverage(2, true)} />);

    expect(container.textContent).toContain("2 archive files were skipped");
    expect(container.textContent).toContain("Only the newest 1000 plans are shown.");
  });

  it("speaks of one skipped file in the singular", () => {
    const { container } = render(<SkippedNotice view={coverage(1, false)} />);

    expect(container.textContent).toContain("1 archive file was skipped");
    expect(container.textContent).not.toContain("newest");
  });
});
