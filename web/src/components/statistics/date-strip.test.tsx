import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { datesOf, DateStrip } from "@/components/statistics/date-strip";
import { formatValue } from "@/components/statistics/format";
import { dayOf } from "@/lib/statistics/days";
import { dayLabel, spanText } from "@/lib/statistics/labels";
import { DEFAULT_PARAMS } from "@/lib/statistics/params";
import type { StatsView } from "@/lib/statistics/view";

const nov = (day: number) => new Date(2026, 10, day);

/// Ten days from Monday 2 November with 0 to 9000 tokens, the dates on the 5th to the 9th.
const DAYS = Array.from({ length: 10 }, (_, index) => ({
  date: `2026-11-${String(index + 2).padStart(2, "0")}`,
  weekday: index % 7,
  value: index * 1000,
  inWindow: index >= 3 && index <= 7,
}));

function view(firstActive: Date | null, from = nov(5)): StatsView {
  return {
    unit: "tokens",
    unitLabel: "Fresh tokens",
    window: { from, to: nov(9), days: 5, preset: null },
    coverage: { firstActive },
    calendar: { max: 9000, days: DAYS },
  } as unknown as StatsView;
}

/// The two ends of the axis line under the chart.
const ends = (container: HTMLElement) =>
  [...container.querySelectorAll(".st-ticks > span")].map((end) => end.textContent);

function mount(firstActive: Date | null = nov(4), height?: number, from?: Date) {
  const onParams = vi.fn();
  const { container } = render(
    <DateStrip
      view={view(firstActive, from)}
      params={DEFAULT_PARAMS}
      onParams={onParams}
      height={height}
    />,
  );
  const first = screen.getByRole("slider", { name: "First day" }) as HTMLInputElement;
  const last = screen.getByRole("slider", { name: "Last day" }) as HTMLInputElement;
  const value = () => container.querySelector(".st-brushed-value")?.textContent;
  const days = () => [...container.querySelectorAll<HTMLElement>(".st-day")];
  return { onParams, container, first, last, value, days };
}

afterEach(cleanup);

describe("DateStrip", () => {
  it("carries the dates in its heading and names the chart with the measure", () => {
    const { value, container } = mount();
    const span = spanText({ from: dayOf(nov(5)), to: dayOf(nov(9)) });
    expect(value()).toBe(`${span}, 5 days`);
    const name = `Fresh tokens per day from ${dayLabel(nov(2))} to today, no archive before ${dayLabel(nov(4))}`;
    expect(screen.getByRole("img", { name })).toBeTruthy();
    expect(ends(container)[1]).toBe("today");
  });

  it("draws one bar per day, dims the days outside the dates and takes its height", () => {
    const { days, container } = mount(nov(2));
    expect(days()).toHaveLength(10);
    expect(days().map((day) => day.hasAttribute("data-out"))).toEqual(
      DAYS.map((day) => !day.inWindow),
    );
    expect(days()[9].style.height).toBe("max(2px, 100%)");
    expect(days()[0].style.height).toBe("0px");
    expect(container.querySelector<HTMLElement>(".st-dayplot")?.style.height).toBe("72px");
    cleanup();
    expect(
      mount(nov(2), 150).container.querySelector<HTMLElement>(".st-dayplot")?.style.height,
    ).toBe("150px");
  });

  it("draws the days before the archive as a flat rule and says where the archive starts", () => {
    const { days, container } = mount(nov(4));
    expect(days().map((day) => day.hasAttribute("data-void"))).toEqual([
      true,
      true,
      ...Array<boolean>(8).fill(false),
    ]);
    // The rule is drawn by the style sheet: a void day takes no height of its own.
    expect(days()[1].style.height).toBe("");
    // On the axis line, which has the room whatever the length of the rule.
    expect(ends(container)[0]).toBe(`${dayLabel(nov(2))}, no archive before ${dayLabel(nov(4))}`);
    expect(container.querySelector(".st-dayplot")?.textContent).toBe("");
  });

  it("says nothing about the archive when it covers the axis, and that there is none yet", () => {
    expect(ends(mount(nov(1)).container)[0]).toBe(dayLabel(nov(2)));
    cleanup();
    const empty = mount(null);
    expect(ends(empty.container)[0]).toBe(`${dayLabel(nov(2))}, no archive yet`);
    expect(empty.days().every((day) => day.hasAttribute("data-void"))).toBe(true);
  });

  it("sets the first and the last date from its grips", () => {
    const { onParams, first, last } = mount();
    expect([first.value, last.value]).toEqual(["3", "7"]);
    expect(first.getAttribute("aria-valuetext")).toBe(`Thu ${dayLabel(nov(5))}`);
    fireEvent.keyDown(first, { key: "ArrowLeft" });
    expect(onParams).toHaveBeenLastCalledWith({
      ...DEFAULT_PARAMS,
      from: "2026-11-04",
      to: "2026-11-09",
    });
    fireEvent.change(last, { target: { value: "9" } });
    expect(onParams).toHaveBeenLastCalledWith({
      ...DEFAULT_PARAMS,
      from: "2026-11-05",
      to: "2026-11-11",
    });
  });

  it("keeps a first date older than the axis when only the last grip moves", () => {
    const { onParams, last } = mount(nov(4), undefined, new Date(2025, 0, 1));
    fireEvent.change(last, { target: { value: "9" } });
    expect(onParams).toHaveBeenLastCalledWith({
      ...DEFAULT_PARAMS,
      from: "2025-01-01",
      to: "2026-11-11",
    });
  });

  it("stops one grip at the other: a single day is the shortest span", () => {
    const { onParams, first } = mount();
    fireEvent.keyDown(first, { key: "End" });
    expect(onParams).toHaveBeenLastCalledWith({
      ...DEFAULT_PARAMS,
      from: "2026-11-09",
      to: "2026-11-09",
    });
  });

  it("moves both dates with a drag of the band", () => {
    const { onParams, container } = mount();
    const brush = container.querySelector(".st-brush") as HTMLElement;
    const box = { left: 0, width: 100, top: 0, bottom: 72 } as DOMRect;
    vi.spyOn(brush, "getBoundingClientRect").mockReturnValue(box);
    const band = container.querySelector(".st-brush-band") as HTMLElement;
    fireEvent.pointerDown(band, { pointerId: 1, button: 0, clientX: 50 });
    fireEvent.pointerMove(brush, { pointerId: 1, clientX: 71 });
    fireEvent.pointerUp(brush, { pointerId: 1, clientX: 71 });
    expect(onParams).toHaveBeenLastCalledWith({
      ...DEFAULT_PARAMS,
      from: "2026-11-07",
      to: "2026-11-11",
    });
  });

  it("puts the day under the pointer in its heading", () => {
    const { container, value } = mount();
    const chart = container.querySelector(".st-brushed-chart") as HTMLElement;
    vi.spyOn(chart, "getBoundingClientRect").mockReturnValue({ left: 0, width: 100 } as DOMRect);
    fireEvent.pointerMove(chart, { clientX: 64, buttons: 0 });
    expect(value()).toBe(`Sun ${dayLabel(nov(8))}: ${formatValue("tokens", 6000)}`);
    fireEvent.pointerLeave(chart);
    expect(value()).toMatch(/, 5 days$/);
  });
});

describe("datesOf", () => {
  it("works the date axis out once per view, for the strip, the measures and the line", () => {
    const shared = view(null);
    const first = datesOf({ view: shared, params: DEFAULT_PARAMS, onParams: vi.fn() });
    const second = datesOf({ view: shared, params: DEFAULT_PARAMS, onParams: vi.fn() });

    expect(second.texts).toBe(first.texts);
    expect(second.days).toBe(first.days);
    expect(datesOf({ view: view(null), params: DEFAULT_PARAMS, onParams: vi.fn() }).texts).not.toBe(
      first.texts,
    );
  });

  it("reports a pick to the caller's own onParams, whichever call built the axis", () => {
    const shared = view(null);
    const early = vi.fn();
    const late = vi.fn();
    datesOf({ view: shared, params: DEFAULT_PARAMS, onParams: early });

    datesOf({ view: shared, params: DEFAULT_PARAMS, onParams: late }).pick(1, 2);

    expect(early).not.toHaveBeenCalled();
    expect(late).toHaveBeenCalledWith(
      expect.objectContaining({ from: "2026-11-03", to: "2026-11-04" }),
    );
  });
});
