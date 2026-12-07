import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { stats, viewOf } from "@/lib/statistics/test-data";
import type { StatsView } from "@/lib/statistics/view";

import { ActivityHeat } from "./activity-heat";

afterEach(cleanup);

/// Saturday 03:00 holds the most time and is left out of the selection.
function view(): StatsView {
  const cells = Array.from({ length: 7 }, () => Array<number>(24).fill(0));
  cells[1][10] = 7200;
  cells[2][14] = 3600;
  cells[5][3] = 9000;
  const base = viewOf(stats([]));
  return {
    ...base,
    selection: { ...base.selection, weekdays: [true, true, true, true, true, false, false] },
    heat: { cells, max: 9000, peak: { day: 1, hour: 10 } },
  };
}

describe("ActivityHeat", () => {
  it("names the busiest selected hour and lists the same cells in its table", () => {
    render(<ActivityHeat view={view()} />);

    expect(
      screen.getByText("Busiest selected hour: Tue 10:00, 2h 00m of agent time."),
    ).toBeTruthy();
    const table = screen.getByRole("table", { name: "Busiest hours in the selection" });
    const rows = within(table).getAllByRole("row").slice(1);
    expect(rows.map((row) => row.textContent)).toEqual(["Tue 10:002h 00m", "Wed 14:001h 00m"]);
    expect(screen.getByRole("img", { name: "Agent hours by weekday and hour" })).toBeTruthy();
  });

  it("hides the busiest-hours table through a wrapper, since sr-only on a table leaves its caption", () => {
    render(<ActivityHeat view={view()} />);

    const table = screen.getByRole("table", { name: "Busiest hours in the selection" });
    expect(table.classList.contains("sr-only")).toBe(false);
    expect(table.parentElement?.classList.contains("sr-only")).toBe(true);
  });

  it("fades a cell outside the selection", () => {
    render(<ActivityHeat view={view()} />);

    expect(screen.getByTitle("Sat 03:00 · 2h 30m").classList.contains("st-hc-out")).toBe(true);
    expect(screen.getByTitle("Tue 10:00 · 2h 00m").classList.contains("st-hc-out")).toBe(false);
  });

  it("mixes its ramp in oklab, which keeps the hue", () => {
    render(<ActivityHeat view={view()} />);

    const busiest = screen.getByTitle("Sat 03:00 · 2h 30m").getAttribute("style");
    expect(busiest).toContain("color-mix(in oklab,");
  });

  it("says so when the selected hours hold no agent time", () => {
    render(<ActivityHeat view={viewOf(stats([]))} />);

    expect(screen.getByText("No agent time in the selected hours.")).toBeTruthy();
  });
});
