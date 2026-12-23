import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { StatsParams } from "@/lib/statistics/params";
import {
  at,
  hour,
  model,
  plan,
  stage,
  stats,
  usage,
  viewOf,
  withWorking,
} from "@/lib/statistics/test-data";

import { AgentsWorking, coverageText } from "./agents-working";

const BOTH_LANES = [model("claude-sonnet-5-6"), model("gpt-6.2-sol", usage(100), "codex")];

/// A plan working on Wednesday 18 November from 09:00: four cells of five minutes with 1, 3,
/// 14 and 2 agents, the busiest 6 main, 4 claude and 4 codex.
function busy() {
  const digest = plan("busy", [stage([hour(at(18, 9), 3600)])], BOTH_LANES);
  return withWorking(digest, at(18, 9), [1, 2, 6, 2], [0, 1, 4, 0], [0, 0, 4, 0]);
}

/// A plan in the same selection that carries no series.
const bare = () => plan("bare", [stage([hour(at(17, 9), 3600)])], BOTH_LANES);

/// One day at a step of fifteen minutes, so 09:00 holds the busiest cell and 09:15 the last.
const ONE_DAY = { from: "2026-11-18", to: "2026-11-18" };

function show(plans = [busy(), bare()], chosen: Partial<StatsParams> = {}, skipped = 0) {
  const data = stats(plans, {
    skipped: { unreadable: 0, oversize: 0, unsupported: 0, working: skipped },
  });
  render(<AgentsWorking view={viewOf(data, chosen)} />);
  return within(screen.getByRole("region", { name: "Agents working at the same time" }));
}

/// The text of the figure whose label is `label`.
const figure = (label: string) => screen.getByText(label).parentElement!.textContent;
const cursor = () => screen.getByRole("slider", { name: "Agents at each step" });
const legend = () =>
  within(screen.getByRole("list", { name: "Kinds of agent" }))
    .getAllByRole("listitem")
    .map((item) => item.textContent);

afterEach(cleanup);

describe("agents working at the same time", () => {
  it("leads with the peak, the usual level and the time at a high level", () => {
    show();

    expect(figure("Peak")).toContain("14");
    expect(figure("Peak")).toContain("Wed, Nov 18, 09:10: 6 main, 4 claude, 4 codex, in 1 plan");
    expect(figure("Usual while working")).toContain("5.0");
    expect(figure("With 7 or more")).toContain("5m");
    expect(figure("With 7 or more")).toContain("25% of the 20m agents were working");
  });

  it("says how many of the plans carry a series, beside what a column stands for", () => {
    const section = show();

    section.getByText(
      "Main agents, claude workers and codex workers across every plan. Each column is the busiest 5 minutes of 6 hours. Recorded for 1 of the 2 plans in this selection.",
    );
  });

  it("draws the chart with its peak named and a legend of the three kinds", () => {
    const section = show();

    section.getByRole("img", { name: "Agents working at once, peak 14" });
    section.getByText("peak 14");
    expect(legend()).toEqual(["Main agents", "Claude workers", "Codex workers"]);
  });

  it("lists the time at each level in ranges", () => {
    show();

    const rows = within(screen.getByRole("list", { name: "Time at each level" }))
      .getAllByRole("listitem")
      .map((item) => item.textContent);
    expect(rows).toEqual([
      "1 to 3 agents at once: 15m",
      "4 to 6 agents at once: 0s",
      "7 to 9 agents at once: 0s",
      "10 to 12 agents at once: 0s",
      "13 or 14 agents at once: 5m",
    ]);
  });

  it("gives the chart as a table of the steps with an agent working", () => {
    show([busy(), bare()], ONE_DAY);

    const table = screen.getByRole("table", { name: "Agents at the busiest moment of each step" });
    const rows = within(table)
      .getAllByRole("row")
      .map((row) => row.textContent);
    expect(rows).toEqual([
      "Step startsAgentsMain agentsClaude workersCodex workers",
      "Wed, Nov 18, 09:0014644",
      "Wed, Nov 18, 09:152200",
    ]);
  });

  it("reads a step to the keyboard: focus shows the busiest, the arrows move along", () => {
    show([busy(), bare()], ONE_DAY);

    expect(cursor().getAttribute("aria-valuetext")).toBe(
      "Wed, Nov 18, 09:00, 14 agents at the busiest: 6 main, 4 claude, 4 codex",
    );
    expect(screen.queryByTestId("agents-reading")).toBeNull();

    fireEvent.focus(cursor());
    expect(screen.getByTestId("agents-reading").textContent).toBe(
      "14 agents at the busiest: 6 main, 4 claude, 4 codexWed, Nov 18, 09:00",
    );

    fireEvent.keyDown(cursor(), { key: "ArrowRight" });
    expect(cursor().getAttribute("aria-valuetext")).toBe(
      "Wed, Nov 18, 09:15, 2 agents at the busiest: 2 main",
    );
    expect(screen.getByTestId("agents-reading").textContent).toContain("Wed, Nov 18, 09:15");

    fireEvent.keyDown(cursor(), { key: "Home" });
    expect(cursor().getAttribute("aria-valuetext")).toBe("Wed, Nov 18, 00:00, No agents working");
    expect(cursor().getAttribute("aria-valuenow")).toBe("1");

    fireEvent.keyDown(cursor(), { key: "End" });
    expect(cursor().getAttribute("aria-valuetext")).toBe("Wed, Nov 18, 23:45, No agents working");
    expect(cursor().getAttribute("aria-valuenow")).toBe(cursor().getAttribute("aria-valuemax"));

    fireEvent.blur(cursor());
    expect(screen.queryByTestId("agents-reading")).toBeNull();
  });

  it("reads the step under the pointer and lets go when it leaves", () => {
    show([busy(), bare()], ONE_DAY);
    vi.spyOn(cursor(), "getBoundingClientRect").mockReturnValue(new DOMRect(100, 0, 960, 200));

    // 09:15 is the 38th of 96 steps: 10px a step from the plot's left edge at 100.
    fireEvent.mouseMove(cursor(), { clientX: 100 + 37 * 10 + 5 });
    expect(screen.getByTestId("agents-reading").textContent).toContain("Wed, Nov 18, 09:15");

    fireEvent.mouseLeave(cursor());
    expect(screen.queryByTestId("agents-reading")).toBeNull();
  });
});

describe("agents working in one lane", () => {
  it("the Claude lane drops codex from the legend, the sentences and the table", () => {
    const section = show([busy(), bare()], { lane: "claude" });

    expect(legend()).toEqual(["Main agents", "Claude workers"]);
    section.getByText(/^Main agents and claude workers across every plan\./);
    expect(figure("Peak")).toContain("10");
    expect(figure("Peak")).toContain("Wed, Nov 18, 09:10: 6 main, 4 claude, in 1 plan");
    expect(screen.queryByRole("columnheader", { name: "Codex workers" })).toBeNull();
  });

  it("the Codex lane shows codex workers alone, with no split to state", () => {
    const section = show([busy(), bare()], { lane: "codex" });

    expect(legend()).toEqual(["Codex workers"]);
    section.getByText(/^Codex workers across every plan\./);
    expect(figure("Peak")).toContain("Wed, Nov 18, 09:10, in 1 plan");
    expect(screen.getAllByRole("columnheader").map((head) => head.textContent)).toEqual([
      "Step starts",
      "Agents",
    ]);
  });
});

describe("agents working without a chart", () => {
  it("says no plan has a series and draws no axes", () => {
    const section = show([bare(), plan("other", [stage([hour(at(16, 9), 3600)])])]);

    section.getByText(
      "None of the 2 plans in this selection has a record of its agents over time. Plans archived before the series was recorded do not carry one.",
    );
    expect(section.queryByRole("img")).toBeNull();
    expect(section.queryByRole("slider")).toBeNull();
    expect(section.queryByRole("list")).toBeNull();
    expect(section.queryByText("Peak")).toBeNull();
  });

  it("says so when the series hold no agent in the selection", () => {
    const idle = withWorking(bare(), at(17, 9), [0, 0]);
    const section = show([idle]);

    section.getByText(
      "Recorded for the one plan in this selection. None of their agents worked in the selected time and lane.",
    );
    expect(section.queryByRole("slider")).toBeNull();
  });

  it("names the series the server left out", () => {
    const section = show([busy(), bare()], {}, 2);

    section.getByText(
      /Recorded for 1 of the 2 plans in this selection; the server left out the series of 2 archived plans, unreadable or over its size limit\.$/,
    );
  });
});

describe("agents coverage sentence", () => {
  const working = (withSeries: number, withoutSeries: number, skipped = 0) =>
    ({ plans: { withSeries, withoutSeries }, skipped }) as Parameters<typeof coverageText>[0];

  it("counts the plans with a series against the selection", () => {
    expect(coverageText(working(6, 12))).toBe("Recorded for 6 of the 18 plans in this selection.");
    expect(coverageText(working(3, 0))).toBe("Recorded for all 3 plans in this selection.");
    expect(coverageText(working(1, 0))).toBe("Recorded for the one plan in this selection.");
  });

  it("says when none carries one, or the selection is empty", () => {
    expect(coverageText(working(0, 1))).toBe(
      "The one plan in this selection has no record of its agents over time. Plans archived before the series was recorded do not carry one.",
    );
    expect(coverageText(working(0, 0))).toBe("No plans in this selection.");
  });

  it("adds the series the server left out", () => {
    expect(coverageText(working(6, 12, 1))).toBe(
      "Recorded for 6 of the 18 plans in this selection; the server left out the series of 1 archived plan, unreadable or over its size limit.",
    );
  });
});
