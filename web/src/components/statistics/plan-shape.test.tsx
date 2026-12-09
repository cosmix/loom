import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { PlanDigest } from "@/api/statistics";
import { at, hour, model, plan, stage, stats, usage, viewOf } from "@/lib/statistics/test-data";

import { PlanShape } from "./plan-shape";
import { gainText, spanAxis, spanTick } from "./shape-plot";

const LONG_NAME = "Rework-the-statistics-reader-so-all-figures-follow-selection";

/// A plan of `stages` stages of one hour each that took `wallHours` from start to finish.
function shaped(id: string, stages: number, wallHours: number, tokens = 1200): PlanDigest {
  const digest = plan(
    id,
    Array.from({ length: stages }, () => stage([hour(at(18, 9), 3600)])),
    [model("claude-sonnet-5-5", usage(tokens))],
  );
  return { ...digest, wall_secs: wallHours * 3600 };
}

/// Three plans: four stages side by side in two hours, two stages in four, one stage in one.
const PLANS = [shaped("wide", 4, 2), shaped("slow", 2, 4), shaped("small", 1, 1)];

function show(plans: PlanDigest[] = PLANS) {
  render(<PlanShape view={viewOf(stats(plans))} />);
  return within(screen.getByRole("region", { name: "Plan shape" }));
}

const figure = (label: string) =>
  within(screen.getByRole("group", { name: "Plan shape" })).getByText(label).parentElement!
    .textContent;
const cursor = () => screen.getByRole("slider", { name: "Plans in the plot" });

afterEach(cleanup);

describe("plan shape", () => {
  it("gives four figures: stages, wall time, gain and fresh tokens per stage", () => {
    show();

    expect(screen.getByRole("group", { name: "Plan shape" }).children).toHaveLength(4);
    expect(figure("Stages per plan")).toBe("Stages per plan2median, the largest has 4");
    expect(figure("Wall time")).toBe("Wall time2h 00mmedian, the longest ran 4h 00m");
    expect(figure("Parallel gain")).toBe(
      "Parallel gain1.0×median execution over wall time, highest 2.0×",
    );
    expect(figure("Fresh tokens per stage")).toBe(
      "Fresh tokens per stage600median plan, 7 stages in all",
    );
  });

  it("sets the figures plain on the card, not in a ruled box of their own", () => {
    show();

    const group = screen.getByRole("group", { name: "Plan shape" });
    expect(group.className).toBe("st-figs");
    expect(group.closest(".st-card")?.querySelector(".st-kpis, .st-kpi")).toBeNull();
  });

  it("plots a dot per plan with the line of one stage at a time and hour ticks", () => {
    const section = show();

    const plot = section.getByRole("img", {
      name: "3 plans by wall time and execution time; the highest gain is 2.0×, Plan wide",
    });
    expect(plot.querySelectorAll(".st-shape-dot")).toHaveLength(3);
    section.getByText("on the line: one stage at a time");
    expect(section.getAllByText("4h")).toHaveLength(2);
    section.getByText("4 stages, 2.0×");
  });

  it("sizes a dot by its stage count", () => {
    show();

    const radii = [...document.querySelectorAll(".st-shape-dot")].map((dot) =>
      Number(dot.getAttribute("r")),
    );
    expect(radii).toEqual([11, 4 + 7 * Math.sqrt(0.5), 7.5]);
  });

  it("gives the plot as a table, longest wall time first", () => {
    show();

    const table = screen.getByRole("table", { name: "Plans by wall time" });
    const rows = within(table)
      .getAllByRole("row")
      .map((row) => row.textContent);
    expect(rows).toEqual([
      "PlanStagesWall timeExecution timeParallel gain",
      "Plan slow24h 00m2h 00m0.5×",
      "Plan wide42h 00m4h 00m2.0×",
      "Plan small11h 00m1h 00m1.0×",
    ]);
  });

  it("reads a plan to the keyboard: focus starts at the highest gain, the arrows move", () => {
    show();

    expect(cursor().getAttribute("aria-valuetext")).toBe(
      "Plan wide: 4 stages, wall time 2h 00m, execution time 4h 00m, 2.0× gain",
    );
    expect(screen.queryByTestId("shape-reading")).toBeNull();

    fireEvent.focus(cursor());
    expect(screen.getByTestId("shape-reading").textContent).toBe(
      "Plan wide4 stages, 2.0× gain2h 00m wall time, 4h 00m execution",
    );
    expect(document.querySelectorAll(".st-shape-ring")).toHaveLength(1);

    fireEvent.keyDown(cursor(), { key: "Home" });
    expect(cursor().getAttribute("aria-valuetext")).toBe(
      "Plan slow: 2 stages, wall time 4h 00m, execution time 2h 00m, 0.5× gain",
    );

    fireEvent.keyDown(cursor(), { key: "End" });
    expect(screen.getByTestId("shape-reading").textContent).toContain("Plan small1 stage, 1.0×");
    expect(cursor().getAttribute("aria-valuenow")).toBe("3");

    fireEvent.blur(cursor());
    expect(screen.queryByTestId("shape-reading")).toBeNull();
  });

  it("reads the dot nearest the pointer, and none out of reach", () => {
    show();
    vi.spyOn(cursor(), "getBoundingClientRect").mockReturnValue(new DOMRect(0, 0, 400, 400));

    // Plan slow sits at the right edge, half way up: 4h of 4h across, 2h of 4h up.
    fireEvent.mouseMove(cursor(), { clientX: 392, clientY: 205 });
    expect(screen.getByTestId("shape-reading").textContent).toContain("Plan slow");

    fireEvent.mouseMove(cursor(), { clientX: 300, clientY: 380 });
    expect(screen.queryByTestId("shape-reading")).toBeNull();
  });

  it("renders a long plan name as text, in the reading and the table", () => {
    const named = { ...shaped("long", 3, 6), plan_name: LONG_NAME };
    show([named, ...PLANS]);

    expect(LONG_NAME).toHaveLength(60);
    fireEvent.focus(cursor());
    fireEvent.keyDown(cursor(), { key: "Home" });
    expect(screen.getByTestId("shape-reading").textContent).toContain(LONG_NAME);
    screen.getByRole("rowheader", { name: LONG_NAME });
  });
});

describe("plan shape at its edges", () => {
  it("says so when the selection holds no plans, and draws no plot", () => {
    const section = show([]);

    section.getByText("No plans in this selection.");
    expect(section.queryByRole("img")).toBeNull();
    expect(section.queryByRole("group")).toBeNull();
  });

  it("names the one plan's own figures in place of medians", () => {
    const section = show([shaped("only", 3, 2)]);

    expect(figure("Stages per plan")).toBe("Stages per plan3in the one plan here");
    expect(figure("Wall time")).toBe("Wall time2h 00mfrom start to finish");
    expect(figure("Parallel gain")).toBe("Parallel gain1.5×execution over wall time");
    expect(figure("Fresh tokens per stage")).toBe("Fresh tokens per stage400over 3 stages");
    section.getByRole("img", {
      name: "1 plan by wall time and execution time; the highest gain is 1.5×, Plan only",
    });
    expect(cursor().getAttribute("aria-valuemax")).toBe("1");
  });

  it("states no gain for plans without a wall time", () => {
    const section = show([shaped("instant", 2, 0)]);

    expect(figure("Parallel gain")).toBe("Parallel gain—no plan here has a wall time");
    section.getByRole("img", { name: "1 plan by wall time and execution time" });
    expect(cursor().getAttribute("aria-valuetext")).toBe(
      "Plan instant: 2 stages, wall time 0s, execution time 2h 00m, no wall time",
    );
    expect(within(screen.getByRole("table")).getAllByRole("cell").at(-1)!.textContent).toBe("—");
    const dot = document.querySelector(".st-shape-dot")!;
    expect(dot.getAttribute("cx")).toBe("0%");
  });
});

describe("plan shape axes", () => {
  it("takes at most four round steps, the last at or above the longest", () => {
    expect(spanAxis(4 * 3600)).toEqual({ top: 14400, ticks: [3600, 7200, 10800, 14400] });
    expect(spanAxis(17.6 * 3600).ticks).toEqual([21600, 43200, 64800]);
    expect(spanAxis(100)).toEqual({ top: 120, ticks: [60, 120] });
    expect(spanAxis(0)).toEqual({ top: 60, ticks: [60] });
  });

  it("steps by whole days past four days", () => {
    expect(spanAxis(9 * 86400).ticks).toEqual([3, 6, 9].map((days) => days * 86400));
  });

  it("labels ticks in hours, minutes below one", () => {
    expect(spanTick(21600)).toBe("6h");
    expect(spanTick(1800)).toBe("30m");
    expect(spanTick(5400)).toBe("1h 30m");
    expect(spanTick(3 * 86400)).toBe("72h");
  });

  it("states a gain only for a plan with a wall time", () => {
    const row = { wallSecs: 3600, gain: 2.24 } as Parameters<typeof gainText>[0];

    expect(gainText(row)).toBe("2.2× gain");
    expect(gainText({ ...row, wallSecs: 0, gain: 0 })).toBe("no wall time");
  });
});
