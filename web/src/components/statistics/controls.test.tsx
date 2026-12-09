import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { dayOf } from "@/lib/statistics/days";
import { spanText } from "@/lib/statistics/labels";
import { DEFAULT_PARAMS, type StatsParams } from "@/lib/statistics/params";
import { at, hour, NOW, plan, stage, stats, viewOf } from "@/lib/statistics/test-data";

import { Controls } from "./controls";

/// One plan per project, each an hour on a weekday of the week before `NOW`.
function archive(projects: readonly string[]) {
  return stats(
    projects.map((name, index) =>
      plan(`p${index}`, [stage([hour(at(17 - index, 10), 3600)])], undefined, name),
    ),
  );
}

function renderControls(
  overrides: Partial<StatsParams> = {},
  projects: string[] = ["alpha", "beta", "gamma"],
) {
  const params = { ...DEFAULT_PARAMS, ...overrides };
  const onParams = vi.fn<(next: StatsParams) => void>();
  const onToggleRates = vi.fn();
  const { container } = render(
    <Controls
      view={viewOf(archive(projects), params)}
      params={params}
      onParams={onParams}
      ratesOpen={false}
      onToggleRates={onToggleRates}
    />,
  );
  const group = (name: string) => within(screen.getByRole("group", { name }));
  const press = (name: string, button: string) =>
    fireEvent.click(group(name).getByRole("button", { name: button }));
  const pressed = (name: string, button: string) =>
    group(name).getByRole("button", { name: button }).getAttribute("aria-pressed");
  const last = () => onParams.mock.lastCall![0];
  return { container, onParams, onToggleRates, press, pressed, last };
}

afterEach(cleanup);

describe("statistics controls", () => {
  it("holds the three time views, each heading carrying its value, at the panel's height", () => {
    const { container } = renderControls({ weekdays: [0, 1, 2, 3, 4] });

    const panel = within(screen.getByRole("region", { name: "Choose the selection" }));
    expect(panel.getByRole("img", { name: /^Fresh tokens per day/ })).toBeTruthy();
    expect(panel.getByRole("group", { name: "Weekdays by fresh tokens" })).toBeTruthy();
    expect(panel.getByRole("group", { name: "Hours of the day by fresh tokens" })).toBeTruthy();
    const heads = [...container.querySelectorAll(".st-brushed-head")].map((head) => [
      head.querySelector(".eyebrow")?.textContent,
      head.querySelector(".st-brushed-value")?.textContent,
    ]);
    const from = new Date(NOW.getFullYear(), NOW.getMonth(), NOW.getDate() - 29);
    expect(heads).toEqual([
      ["Dates", `${spanText({ from: dayOf(from), to: dayOf(NOW) })}, 30 days`],
      ["Weekdays", "Mon–Fri"],
      ["Hours", "all day"],
    ]);
    const plots = [
      ...container.querySelectorAll<HTMLElement>(".st-panel :is(.st-dayplot, .st-prof)"),
    ];
    expect(plots.map((plot) => plot.style.height)).toEqual(["72px", "72px", "72px"]);
  });

  it("reads all week and all day in the headings while nothing is narrowed, as the line does", () => {
    const { container } = renderControls();

    const values = [...container.querySelectorAll(".st-brushed-head")].map((head) => [
      head.querySelector(".eyebrow")?.textContent,
      head.querySelector(".st-brushed-value")?.textContent,
    ]);
    expect(values.slice(1)).toEqual([
      ["Weekdays", "all week"],
      ["Hours", "all day"],
    ]);
  });

  it("names its option groups without a When or a What heading", () => {
    renderControls();

    const panel = within(screen.getByRole("region", { name: "Choose the selection" }));
    for (const name of ["Date shortcuts", "Measure", "Lane", "Projects"]) {
      expect(panel.getByRole("group", { name })).toBeTruthy();
    }
    expect(panel.queryByText("When")).toBeNull();
    expect(panel.queryByText("What")).toBeNull();
  });

  it("a date shortcut clears explicit days and sizes the buckets", () => {
    const { press, pressed, last } = renderControls({ from: "2026-11-01", to: "2026-11-02" });
    for (const label of ["7 days", "30 days", "90 days", "1 year", "All"]) {
      expect(pressed("Date shortcuts", label)).toBe("false");
    }

    press("Date shortcuts", "1 year");

    expect(last()).toMatchObject({ range: 365, from: null, to: null, bucket: "month" });
  });

  it("the charts write the dates, the weekdays and the hours", () => {
    const { last } = renderControls();

    fireEvent.keyDown(screen.getByRole("slider", { name: "Last day" }), { key: "ArrowLeft" });
    expect(last()).toMatchObject({ from: "2026-10-22", to: "2026-11-19" });
    fireEvent.click(screen.getByRole("button", { name: /^Sunday/ }));
    expect(last().weekdays).toEqual([0, 1, 2, 3, 4, 5]);
    fireEvent.click(screen.getByRole("button", { name: /^00:00/ }));
    expect(last().hours).toEqual(Array.from({ length: 23 }, (_, index) => index + 1));
  });

  it("measure and lane set their parameter", () => {
    const { press, last } = renderControls();
    press("Measure", "Weighted");
    expect(last().unit).toBe("weighted");
    press("Lane", "Codex");
    expect(last().lane).toBe("codex");
  });

  it("a project chip toggles, and losing the last one selects every project", () => {
    const first = renderControls();
    first.press("Projects", "beta 1");
    expect(first.last().projects).toEqual(["alpha", "gamma"]);
    cleanup();

    const second = renderControls({ projects: ["beta"] });
    second.press("Projects", "beta 1");
    expect(second.last().projects).toEqual([]);
    cleanup();

    const third = renderControls({ projects: ["alpha", "gamma"] });
    third.press("Projects", "beta 1");
    expect(third.last().projects).toEqual([]);
  });

  it("shows a chosen project absent from the window as a pressed chip that turns off", () => {
    const { pressed, press, last } = renderControls({ projects: ["gone"] });

    expect(pressed("Projects", "gone 0")).toBe("true");
    expect(pressed("Projects", "alpha 1")).toBe("false");

    press("Projects", "gone 0");

    expect(last().projects).toEqual([]);
  });

  it("a long project name keeps its full value in the title", () => {
    const name = "a-very-long-project-name-".repeat(3);
    renderControls({}, [name]);

    const chip = within(screen.getByRole("group", { name: "Projects" })).getByRole("button");
    expect(chip.getAttribute("title")).toBe(name);
  });

  it("the compare toggle reports the comparison and turns it off and on", () => {
    const on = renderControls();
    const name = "Compare with the period before";
    expect(screen.getByRole("button", { name }).getAttribute("aria-pressed")).toBe("true");
    fireEvent.click(screen.getByRole("button", { name }));
    expect(on.last().compare).toBe(false);
    cleanup();

    const off = renderControls({ compare: false });
    expect(screen.getByRole("button", { name }).getAttribute("aria-pressed")).toBe("false");
    fireEvent.click(screen.getByRole("button", { name }));
    expect(off.last().compare).toBe(true);
  });

  it("disables the compare toggle with its reason when All has no period before", () => {
    const { onParams } = renderControls({ range: "all" });
    const toggle = screen.getByRole("button", { name: "No period before All" });
    expect(toggle.hasAttribute("disabled")).toBe(true);

    fireEvent.click(toggle);

    expect(onParams).not.toHaveBeenCalled();
  });

  it("the rate card button reports its state", () => {
    const { onToggleRates } = renderControls();
    const button = screen.getByRole("button", { name: "Rate card" });
    expect(button.getAttribute("aria-expanded")).toBe("false");

    fireEvent.click(button);

    expect(onToggleRates).toHaveBeenCalledOnce();
  });

  it("Reset selection restores the filters and keeps the measure and the comparison", () => {
    const { last } = renderControls({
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
      bucket: "day",
      weekdays: [],
      hours: [],
      projects: [],
      lane: "all",
      unit: "cost",
      compare: false,
    });
  });

  it("Change selection moves focus to the panel's first control, the first grip of the dates", () => {
    renderControls();

    fireEvent.click(screen.getByRole("button", { name: "Change selection" }));

    expect(document.activeElement).toBe(screen.getByRole("slider", { name: "First day" }));
  });
});
