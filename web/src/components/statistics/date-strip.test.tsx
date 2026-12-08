import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { DateStrip } from "@/components/statistics/date-strip";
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

function mount(firstActive: Date | null = nov(4), height?: number) {
  const onParams = vi.fn();
  const { container } = render(
    <DateStrip
      view={view(firstActive)}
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
    const ends = [...container.querySelectorAll(".st-ticks > span")].map((n) => n.textContent);
    expect(ends).toEqual([dayLabel(nov(2)), "today"]);
  });

  it("draws one bar per day, dims the days outside the dates and takes its height", () => {
    const { days, container } = mount(nov(2));
    expect(days()).toHaveLength(10);
    expect(days().map((day) => day.hasAttribute("data-out"))).toEqual(
      DAYS.map((day) => !day.inWindow),
    );
    expect(days()[9].style.height).toBe("max(2px, 100%)");
    expect(days()[0].style.height).toBe("0px");
    expect(container.querySelector<HTMLElement>(".st-days")?.style.height).toBe("72px");
    cleanup();
    expect(mount(nov(2), 150).container.querySelector<HTMLElement>(".st-days")?.style.height).toBe(
      "150px",
    );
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
    const note = container.querySelector<HTMLElement>(".st-days-void");
    expect(note?.textContent).toBe(`no archive before ${dayLabel(nov(4))}`);
    expect(note?.style.width).toBe("20%");
  });

  it("says nothing about the archive when it covers the axis, and that there is none yet", () => {
    expect(mount(nov(1)).container.querySelector(".st-days-void")).toBeNull();
    cleanup();
    const empty = mount(null);
    expect(empty.container.querySelector(".st-days-void")?.textContent).toBe("no archive yet");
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
