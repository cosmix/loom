import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { DEFAULT_PARAMS, type StatsParams } from "@/lib/statistics/params";
import type { StatsView } from "@/lib/statistics/view";

import { SelectionLine } from "./selection-line";

type Comparison = StatsView["comparison"];

const BEFORE = { from: 20_372, to: 20_401 };

function viewFor(params: StatsParams, projects: string[], comparison: Comparison): StatsView {
  const flags = (chosen: readonly number[], size: number) =>
    Array.from({ length: size }, (_, i) => chosen.length === 0 || chosen.includes(i));
  return {
    window: { from: new Date(2026, 10, 10), to: new Date(2026, 11, 9), days: 30, preset: 30 },
    selection: { weekdays: flags(params.weekdays, 7), hours: flags(params.hours, 24), label: "" },
    unitLabel: { tokens: "Fresh tokens", weighted: "Weighted units", cost: "Cost at your rates" }[
      params.unit
    ],
    comparison,
    projects: projects.map((name) => ({
      name,
      plans: 1,
      selected: params.projects.length === 0 || params.projects.includes(name),
    })),
  } as unknown as StatsView;
}

function renderLine(
  overrides: Partial<StatsParams> = {},
  options: { projects?: string[]; comparison?: Comparison } = {},
) {
  const params = { ...DEFAULT_PARAMS, ...overrides };
  const onParams = vi.fn<(next: StatsParams) => void>();
  const onChangeSelection = vi.fn();
  const comparison = options.comparison ?? { state: "ready", before: BEFORE };
  const view = viewFor(params, options.projects ?? ["alpha", "beta"], comparison);
  render(
    <SelectionLine
      view={view}
      params={params}
      onParams={onParams}
      onChangeSelection={onChangeSelection}
    />,
  );
  const tag = (filter: string) => {
    const element = document.querySelector<HTMLElement>(`[data-filter="${filter}"]`);
    if (!element) throw new Error(`no ${filter} tag`);
    return element;
  };
  return { onParams, onChangeSelection, tag, last: () => onParams.mock.lastCall![0] };
}

afterEach(cleanup);

describe("selection line", () => {
  it("reads every default back untinted, with nothing to remove", () => {
    const { tag } = renderLine();

    expect(tag("weekdays").textContent).toBe("all week");
    expect(tag("hours").textContent).toBe("all day");
    expect(tag("projects").textContent).toBe("all projects");
    expect(tag("measure").textContent).toBe("fresh tokens");
    expect(tag("dates").textContent).toMatch(/Nov.*Dec/);
    expect(document.querySelectorAll("[data-changed]").length).toBe(0);
    expect(screen.queryByRole("button", { name: /^Remove filter/ })).toBeNull();
  });

  it("names both years of a date span that crosses one", () => {
    const params = { ...DEFAULT_PARAMS, from: "2025-12-20", to: "2026-01-05" };
    const view = {
      ...viewFor(params, [], { state: "off", before: null }),
      window: { from: new Date(2025, 11, 20), to: new Date(2026, 0, 5), days: 17, preset: null },
    } as StatsView;

    render(
      <SelectionLine view={view} params={params} onParams={vi.fn()} onChangeSelection={vi.fn()} />,
    );

    expect(screen.getByText(/2025.*2026/)).toBeTruthy();
  });

  it("weekday and hour tags read the selection and tint when it differs", () => {
    const { tag } = renderLine({ weekdays: [0, 1, 2, 3, 4], hours: [9, 10, 11, 12] });

    expect(tag("weekdays").textContent).toContain("Mon–Fri");
    expect(tag("weekdays").getAttribute("data-changed")).toBe("true");
    expect(tag("hours").textContent).toContain("09:00–13:00");
    expect(tag("hours").getAttribute("data-changed")).toBe("true");
    expect(tag("dates").getAttribute("data-changed")).toBeNull();
  });

  it("the weekday remove button clears only the weekdays", () => {
    const { last } = renderLine({ weekdays: [5, 6], hours: [10], unit: "weighted" });

    fireEvent.click(screen.getByRole("button", { name: "Remove filter: Sat–Sun" }));

    expect(last()).toMatchObject({ weekdays: [], hours: [10], unit: "weighted" });
  });

  it("the hour remove button clears only the hours", () => {
    const { last } = renderLine({ weekdays: [0], hours: [10, 11] });

    fireEvent.click(screen.getByRole("button", { name: "Remove filter: 10:00–12:00" }));

    expect(last()).toMatchObject({ weekdays: [0], hours: [] });
  });

  it("the dates remove button restores the default window and its buckets", () => {
    const { last } = renderLine({ range: 365, bucket: "month", weekdays: [0] });

    fireEvent.click(
      within(document.querySelector<HTMLElement>('[data-filter="dates"]')!).getByRole("button"),
    );

    expect(last()).toMatchObject({ range: 30, from: null, to: null, bucket: "day", weekdays: [0] });
  });

  it("explicit days tint the dates tag too", () => {
    const { tag } = renderLine({ from: "2026-11-01", to: "2026-11-02" });

    expect(tag("dates").getAttribute("data-changed")).toBe("true");
  });

  it("the projects tag names the chosen projects and its button selects them all again", () => {
    const { tag, last } = renderLine({ projects: ["beta"] });

    expect(tag("projects").textContent).toContain("beta");
    fireEvent.click(screen.getByRole("button", { name: "Remove filter: beta" }));

    expect(last().projects).toEqual([]);
  });

  it("folds many projects and keeps a long name's full value in a title", () => {
    const long = "a-very-long-project-name-".repeat(3);
    const names = [long, "b", "c", "d", "e"];
    const { tag } = renderLine({ projects: names }, { projects: [...names, "f"] });

    expect(tag("projects").querySelector(`[title="${long}"]`)).toBeTruthy();
    const more = tag("projects").querySelector('[title="d, e"]');
    expect(more?.textContent).toBe("+2 more");
  });

  it("the measure tag shows a chosen measure and its button returns to tokens", () => {
    const { tag, last } = renderLine({ unit: "cost" });

    expect(tag("measure").textContent).toContain("cost at your rates");
    fireEvent.click(screen.getByRole("button", { name: "Remove filter: cost at your rates" }));

    expect(last().unit).toBe("tokens");
  });

  it("a chosen lane gets a tag, and the default lane none", () => {
    const first = renderLine({ lane: "codex" });
    expect(first.tag("lane").textContent).toContain("Codex only");
    fireEvent.click(screen.getByRole("button", { name: "Remove filter: Codex only" }));
    expect(first.last().lane).toBe("all");
    cleanup();

    renderLine();
    expect(document.querySelector('[data-filter="lane"]')).toBeNull();
  });

  it("names the compared period on the toggle, which turns the comparison off", () => {
    const { last } = renderLine();
    const toggle = screen.getByRole("button", { name: /^Compared with/ });
    expect(toggle.getAttribute("aria-pressed")).toBe("true");

    fireEvent.click(toggle);

    expect(last().compare).toBe(false);
  });

  it("offers to compare when it is off", () => {
    const { last } = renderLine({ compare: false }, { comparison: { state: "off", before: null } });
    const toggle = screen.getByRole("button", { name: "Compare with the period before" });
    expect(toggle.getAttribute("aria-pressed")).toBe("false");

    fireEvent.click(toggle);

    expect(last().compare).toBe(true);
  });

  it("disables the toggle with its reason when All has no period before", () => {
    const { onParams } = renderLine(
      { range: "all" },
      { comparison: { state: "all", before: null } },
    );
    const toggle = screen.getByRole("button", { name: "No period before All" });
    expect(toggle.hasAttribute("disabled")).toBe(true);

    fireEvent.click(toggle);

    expect(onParams).not.toHaveBeenCalled();
  });

  it("Reset selection restores the filters and keeps the measure and the comparison", () => {
    const { last } = renderLine({
      range: 7,
      weekdays: [1],
      hours: [3],
      projects: ["alpha"],
      lane: "claude",
      unit: "cost",
      compare: false,
    });

    fireEvent.click(screen.getByRole("button", { name: "Reset selection" }));

    expect(last()).toMatchObject({
      range: 30,
      from: null,
      weekdays: [],
      hours: [],
      projects: [],
      lane: "all",
      unit: "cost",
      compare: false,
    });
  });

  it("Change selection asks the panel to take the focus", () => {
    const { onChangeSelection } = renderLine();

    fireEvent.click(screen.getByRole("button", { name: "Change selection" }));

    expect(onChangeSelection).toHaveBeenCalledOnce();
  });
});
