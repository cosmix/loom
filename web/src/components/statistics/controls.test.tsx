import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { DEFAULT_PARAMS, type StatsParams } from "@/lib/statistics/params";
import type { StatsView } from "@/lib/statistics/view";

import { Controls } from "./controls";

function viewFor(params: StatsParams, projects: string[]): StatsView {
  const flags = (chosen: readonly number[], size: number) =>
    Array.from({ length: size }, (_, i) => chosen.length === 0 || chosen.includes(i));
  return {
    window: { from: new Date(2026, 10, 1), to: new Date(2026, 10, 30), days: 30, preset: 30 },
    selection: { weekdays: flags(params.weekdays, 7), hours: flags(params.hours, 24), label: "" },
    coverage: { firstActive: new Date(2026, 0, 1) },
    unitLabel: "Fresh tokens",
    comparison: { state: "off", before: null },
    projects: projects.map((name) => ({
      name,
      plans: 2,
      selected: params.projects.length === 0 || params.projects.includes(name),
    })),
  } as unknown as StatsView;
}

function renderControls(
  overrides: Partial<StatsParams> = {},
  projects: string[] = ["alpha", "beta", "gamma"],
) {
  const params = { ...DEFAULT_PARAMS, ...overrides };
  const onParams = vi.fn<(next: StatsParams) => void>();
  const onToggleRates = vi.fn();
  render(
    <Controls
      view={viewFor(params, projects)}
      params={params}
      onParams={onParams}
      ratesOpen={false}
      onToggleRates={onToggleRates}
    />,
  );
  const group = (name: RegExp) => within(screen.getByRole("group", { name }));
  const press = (name: RegExp, button: string) =>
    fireEvent.click(group(name).getByRole("button", { name: button }));
  const pressed = (name: RegExp, button: string) =>
    group(name).getByRole("button", { name: button }).getAttribute("aria-pressed");
  return { onParams, onToggleRates, press, pressed, last: () => onParams.mock.lastCall![0] };
}

afterEach(cleanup);

describe("statistics controls", () => {
  it("holds dates in When and measure, lane and projects in What, and no weekday or hour group", () => {
    renderControls();

    const panel = within(screen.getByRole("region", { name: "Choose the selection" }));
    for (const name of [/^Dates/, /^Measure/, /^Lane/, /^Projects/]) {
      expect(panel.getByRole("group", { name })).toBeTruthy();
    }
    expect(screen.queryByRole("group", { name: /^Weekdays/ })).toBeNull();
    expect(screen.queryByRole("group", { name: /^Hours/ })).toBeNull();
    expect(screen.queryByRole("button", { name: "Mon–Fri" })).toBeNull();
  });

  it("a date preset clears explicit days and sizes the buckets", () => {
    const { press, pressed, last } = renderControls({ from: "2026-11-01", to: "2026-11-02" });
    for (const label of ["7 days", "30 days", "90 days", "1 year", "All"]) {
      expect(pressed(/^Dates/, label)).toBe("false");
    }

    press(/^Dates/, "1 year");

    expect(last()).toMatchObject({ range: 365, from: null, to: null, bucket: "month" });
  });

  it("measure and lane set their parameter", () => {
    const { press, last } = renderControls();
    press(/^Measure/, "Weighted");
    expect(last().unit).toBe("weighted");
    press(/^Lane/, "Codex");
    expect(last().lane).toBe("codex");
  });

  it("the rate card button sits with the measure and reports its state", () => {
    const { onToggleRates } = renderControls();
    const button = screen.getByRole("button", { name: "Rate card" });
    expect(button.getAttribute("aria-expanded")).toBe("false");

    fireEvent.click(button);

    expect(onToggleRates).toHaveBeenCalledOnce();
  });

  it("a project chip toggles, and losing the last one selects every project", () => {
    const first = renderControls();
    first.press(/^Projects/, "beta 2");
    expect(first.last().projects).toEqual(["alpha", "gamma"]);
    cleanup();

    const second = renderControls({ projects: ["beta"] });
    second.press(/^Projects/, "beta 2");
    expect(second.last().projects).toEqual([]);
    cleanup();

    const third = renderControls({ projects: ["alpha", "gamma"] });
    third.press(/^Projects/, "beta 2");
    expect(third.last().projects).toEqual([]);
  });

  it("a long project name keeps its full value in the title", () => {
    const name = "a-very-long-project-name-".repeat(3);
    renderControls({}, [name]);

    const chip = within(screen.getByRole("group", { name: /^Projects/ })).getByRole("button");
    expect(chip.getAttribute("title")).toBe(name);
  });

  it("Change selection moves focus to the pressed date preset", () => {
    renderControls();

    fireEvent.click(screen.getByRole("button", { name: "Change selection" }));

    const preset = within(screen.getByRole("group", { name: /^Dates/ })).getByRole("button", {
      name: "30 days",
    });
    expect(document.activeElement).toBe(preset);
  });
});
