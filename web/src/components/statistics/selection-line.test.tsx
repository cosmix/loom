import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { DEFAULT_PARAMS, type StatsParams } from "@/lib/statistics/params";
import type { StatsView } from "@/lib/statistics/view";

import panelSheet from "./statistics-panel.css?raw";
import { SelectionLine } from "./selection-line";

/// Ten days from Monday 2 November, the dates on the 5th to the 9th.
const DAYS = Array.from({ length: 10 }, (_, index) => ({
  date: `2026-11-${String(index + 2).padStart(2, "0")}`,
  weekday: index % 7,
  value: index,
  inWindow: index >= 3 && index <= 7,
}));

function viewFor(params: StatsParams, projects: string[]): StatsView {
  const flags = (chosen: readonly number[], size: number) =>
    Array.from({ length: size }, (_, i) => chosen.length === 0 || chosen.includes(i));
  return {
    window: { from: new Date(2026, 10, 5), to: new Date(2026, 10, 9), days: 5, preset: null },
    selection: { weekdays: flags(params.weekdays, 7), hours: flags(params.hours, 24) },
    coverage: { firstActive: new Date(2026, 10, 2) },
    calendar: { max: 9, days: DAYS },
    unitLabel: { tokens: "Fresh tokens", weighted: "Weighted units", cost: "Cost at your rates" }[
      params.unit
    ],
    projects: projects.map((name) => ({
      name,
      plans: 1,
      selected: params.projects.length === 0 || params.projects.includes(name),
    })),
  } as unknown as StatsView;
}

function renderLine(
  overrides: Partial<StatsParams> = {},
  projects = ["alpha", "beta"],
  shown = true,
) {
  const params = { ...DEFAULT_PARAMS, ...overrides };
  const onParams = vi.fn<(next: StatsParams) => void>();
  const onChangeSelection = vi.fn();
  const { container } = render(
    <SelectionLine
      view={viewFor(params, projects)}
      params={params}
      onParams={onParams}
      onChangeSelection={onChangeSelection}
      onHide={vi.fn()}
      shown={shown}
    />,
  );
  const tag = (filter: string) => {
    const element = container.querySelector<HTMLElement>(`[data-filter="${filter}"]`);
    if (!element) throw new Error(`no ${filter} tag`);
    return element;
  };
  return { container, onParams, onChangeSelection, tag, last: () => onParams.mock.lastCall![0] };
}

/// The props of a strip on the default selection, for the tests that rerender it.
const lineProps = () => ({
  view: viewFor(DEFAULT_PARAMS, ["alpha"]),
  params: DEFAULT_PARAMS,
  onParams: vi.fn(),
  onChangeSelection: vi.fn(),
  onHide: vi.fn(),
});

afterEach(cleanup);

describe("selection line", () => {
  it("reads every default back untinted, with nothing to remove", () => {
    const { tag } = renderLine();

    expect(tag("weekdays").textContent).toBe("all week");
    expect(tag("hours").textContent).toBe("all day");
    expect(tag("projects").textContent).toBe("all projects");
    expect(tag("measure").textContent).toBe("fresh tokens");
    expect(tag("dates").textContent).toMatch(/5.*9/);
    expect(document.querySelectorAll("[data-changed]").length).toBe(0);
    expect(screen.queryByRole("button", { name: /^Remove filter/ })).toBeNull();
  });

  it("draws the dates as a miniature hidden from assistive technology, and writes them as text", () => {
    const { container, tag } = renderLine();

    const mini = container.querySelector<HTMLElement>(".st-line-mini")!;
    expect(mini.getAttribute("aria-hidden")).toBe("true");
    expect(mini.querySelectorAll(".st-day")).toHaveLength(DAYS.length);
    const band = mini.querySelector<HTMLElement>(".st-line-band")!;
    expect([band.style.left, band.style.right]).toEqual(["30%", "20%"]);
    // No image, slider or button of the miniature reaches the accessibility tree.
    const line = within(screen.getByRole("region", { name: "Current selection" }));
    expect(line.queryByRole("img")).toBeNull();
    expect(line.queryByRole("slider")).toBeNull();
    expect(mini.querySelector("button, input, [tabindex]")).toBeNull();
    expect(mini.contains(tag("dates"))).toBe(false);
    expect(line.getByText(tag("dates").textContent)).toBe(tag("dates"));
  });

  it("shows only once the panel has scrolled away", () => {
    const hidden = renderLine({}, ["alpha"], false);
    expect(hidden.container.querySelector(".st-line")?.hasAttribute("data-shown")).toBe(false);
    cleanup();

    const shown = renderLine();
    expect(shown.container.querySelector(".st-line")?.getAttribute("data-shown")).toBe("true");
  });

  it("leaves the landmark list at rest and joins it once shown", () => {
    // jsdom has no stylesheet of its own: the page's rule is what hides the strip.
    const style = document.createElement("style");
    style.textContent = panelSheet;
    document.head.append(style);
    try {
      const props = lineProps();
      const { rerender } = render(<SelectionLine {...props} shown={false} />);
      expect(screen.queryByRole("region", { name: "Current selection" })).toBeNull();
      expect(screen.queryByRole("button", { name: "Change selection" })).toBeNull();

      rerender(<SelectionLine {...props} shown />);
      expect(screen.getByRole("region", { name: "Current selection" })).toBeTruthy();
      expect(screen.getByRole("button", { name: "Change selection" })).toBeTruthy();
    } finally {
      style.remove();
    }
  });

  it("moves the focus to the panel when it hides with the focus inside", () => {
    const props = lineProps();
    const { rerender } = render(<SelectionLine {...props} shown />);
    rerender(<SelectionLine {...props} shown={false} />);
    // Focus was elsewhere: nothing to move.
    expect(props.onHide).not.toHaveBeenCalled();

    rerender(<SelectionLine {...props} shown />);
    screen.getByRole("button", { name: "Change selection" }).focus();
    rerender(<SelectionLine {...props} shown={false} />);

    expect(props.onHide).toHaveBeenCalledOnce();
  });

  it("holds the way back to the panel and no reset or comparison of its own", () => {
    const { onChangeSelection } = renderLine();
    const line = within(screen.getByRole("region", { name: "Current selection" }));
    expect(line.getAllByRole("button").map((button) => button.textContent)).toEqual([
      "Change selection",
    ]);

    fireEvent.click(line.getByRole("button", { name: "Change selection" }));

    expect(onChangeSelection).toHaveBeenCalledOnce();
  });

  it("names both years of a date span that crosses one", () => {
    const params = { ...DEFAULT_PARAMS, from: "2025-12-20", to: "2026-01-05" };
    const view = {
      ...viewFor(params, []),
      window: { from: new Date(2025, 11, 20), to: new Date(2026, 0, 5), days: 17, preset: null },
    } as StatsView;

    render(
      <SelectionLine
        view={view}
        params={params}
        onParams={vi.fn()}
        onChangeSelection={vi.fn()}
        onHide={vi.fn()}
        shown
      />,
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

  it("moves the focus to Change selection when a removed filter takes its button away", () => {
    renderLine({ weekdays: [5, 6] });
    const remove = screen.getByRole("button", { name: "Remove filter: Sat–Sun" });
    remove.focus();

    fireEvent.click(remove);

    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Change selection" }));
  });

  it("the hour remove button clears only the hours", () => {
    const { last } = renderLine({ weekdays: [0], hours: [10, 11] });

    fireEvent.click(screen.getByRole("button", { name: "Remove filter: 10:00–12:00" }));

    expect(last()).toMatchObject({ weekdays: [0], hours: [] });
  });

  it("the dates remove button restores the default window and its buckets", () => {
    const { tag, last } = renderLine({ range: 365, bucket: "month", weekdays: [0] });

    fireEvent.click(within(tag("dates")).getByRole("button"));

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

  it("names a chosen project the window has no slice of, and its button clears it", () => {
    const { tag, last } = renderLine({ projects: ["beta"] }, ["alpha"]);

    expect(tag("projects").textContent).toContain("beta");
    expect(tag("projects").getAttribute("data-changed")).toBe("true");
    fireEvent.click(screen.getByRole("button", { name: "Remove filter: beta" }));

    expect(last().projects).toEqual([]);
  });

  it("folds many projects and keeps a long name's full value in a title", () => {
    const long = "a-very-long-project-name-".repeat(3);
    const names = [long, "b", "c", "d", "e"];
    const { tag } = renderLine({ projects: names }, [...names, "f"]);

    expect(tag("projects").querySelector(`[title="${long}"]`)).toBeTruthy();
    const more = tag("projects").querySelector('[title="c, d, e"]');
    expect(more?.textContent).toBe("+3 more: c, d, e");
    expect(more?.querySelector(".sr-only")?.textContent).toBe(": c, d, e");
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
});
