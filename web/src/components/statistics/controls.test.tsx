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
  render(<Controls view={viewFor(params, projects)} params={params} onParams={onParams} />);
  const group = (name: RegExp) => within(screen.getByRole("group", { name }));
  const press = (name: RegExp, button: string) =>
    fireEvent.click(group(name).getByRole("button", { name: button }));
  const pressed = (name: RegExp, button: string) =>
    group(name).getByRole("button", { name: button }).getAttribute("aria-pressed");
  return { onParams, press, pressed, last: () => onParams.mock.lastCall![0] };
}

afterEach(cleanup);

describe("statistics controls", () => {
  it("names both years of a date span that crosses one", () => {
    const window = { from: new Date(2025, 11, 20), to: new Date(2026, 0, 5), days: 17 };
    const view = { ...viewFor(DEFAULT_PARAMS, []), window: { ...window, preset: null } };

    render(<Controls view={view} params={DEFAULT_PARAMS} onParams={vi.fn()} />);

    expect(screen.getByRole("group", { name: /^Dates.*2025.*2026.*17 days/ })).toBeTruthy();
  });

  it("a date preset clears explicit days and sizes the buckets", () => {
    const { press, pressed, last } = renderControls({ from: "2026-11-01", to: "2026-11-02" });
    for (const label of ["7 days", "30 days", "90 days", "1 year", "All"]) {
      expect(pressed(/^Dates/, label)).toBe("false");
    }

    press(/^Dates/, "1 year");

    expect(last()).toMatchObject({ range: 365, from: null, to: null, bucket: "month" });
  });

  it("the working week preset sets five days and a second click clears them", () => {
    const first = renderControls();
    first.press(/^Weekdays/, "Mon–Fri");
    expect(first.last().weekdays).toEqual([0, 1, 2, 3, 4]);
    cleanup();

    const second = renderControls({ weekdays: [0, 1, 2, 3, 4] });
    expect(second.pressed(/^Weekdays/, "Mon–Fri")).toBe("true");
    expect(second.pressed(/^Weekdays/, "Sat")).toBe("false");
    second.press(/^Weekdays/, "Mon–Fri");
    expect(second.last().weekdays).toEqual([]);
  });

  it("clicking a weekday of every day leaves that day out", () => {
    const { press, last } = renderControls();
    press(/^Weekdays/, "Wed");
    expect(last().weekdays).toEqual([0, 1, 3, 4, 5, 6]);
  });

  it("an hour preset sets its run and the label states it", () => {
    const { press, pressed, last } = renderControls({ hours: [18, 19, 20, 21, 22, 23] });
    expect(screen.getByRole("group", { name: "Hours · 18:00–00:00" })).toBeTruthy();
    expect(pressed(/^Hours/, "18–24")).toBe("true");
    press(/^Hours/, "09–18");
    expect(last().hours).toEqual([9, 10, 11, 12, 13, 14, 15, 16, 17]);
    press(/^Hours/, "All day");
    expect(last().hours).toEqual([]);
  });

  it("measure and lane set their parameter", () => {
    const { press, last } = renderControls();
    press(/^Measure/, "Weighted");
    expect(last().unit).toBe("weighted");
    press(/^Lane/, "Codex");
    expect(last().lane).toBe("codex");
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
});
