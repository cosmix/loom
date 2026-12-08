import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { formatShare, formatValue } from "@/components/statistics/format";
import { MetricStrip } from "@/components/statistics/metric-strip";
import { dayLabel, spanText } from "@/lib/statistics/labels";
import { dayOf } from "@/lib/statistics/days";
import { DEFAULT_PARAMS } from "@/lib/statistics/params";
import type { StatsView } from "@/lib/statistics/view";

/// Ten days from Monday 2 November, the dates on the 5th to the 9th.
const DAYS = Array.from({ length: 10 }, (_, index) => ({
  date: `2026-11-${String(index + 2).padStart(2, "0")}`,
  weekday: index % 7,
  value: index,
  inWindow: index >= 3 && index <= 7,
}));

const series = (key: string, label: string, selected: number, max: number) => ({
  key,
  label,
  selected,
  max,
  values: DAYS.map(() => max),
});

function view(from: Date): StatsView {
  return {
    unit: "tokens",
    window: { from, to: new Date(2026, 10, 9), days: 5, preset: null },
    coverage: { firstActive: new Date(2026, 10, 2) },
    calendar: { max: 9, days: DAYS },
    series: [
      series("value", "Fresh tokens", 12000, 4000),
      series("agent", "Agent time", 5400, 3600),
      series("plans", "Plans active", 3, 2),
      series("friction", "Friction", 0.25, 0.5),
      series("cacheHit", "Cache hit", 0.9, 1),
    ],
  } as unknown as StatsView;
}

function mount(from = new Date(2026, 10, 5)) {
  const onParams = vi.fn();
  const { container } = render(
    <MetricStrip view={view(from)} params={DEFAULT_PARAMS} onParams={onParams} />,
  );
  const first = screen.getByRole("slider", { name: "First day of the measures" });
  const last = screen.getByRole("slider", { name: "Last day of the measures" });
  return { onParams, container, first: first as HTMLInputElement, last: last as HTMLInputElement };
}

afterEach(cleanup);

describe("MetricStrip", () => {
  it("has one date slider for its five rows", () => {
    const { first, last } = mount();
    expect(screen.getAllByRole("slider")).toHaveLength(2);
    expect([first.value, last.value]).toEqual(["3", "7"]);
    expect(first.getAttribute("aria-valuetext")).toBe(`Thu ${dayLabel(new Date(2026, 10, 5))}`);
    const rows = screen.getAllByRole("img").map((row) => row.getAttribute("aria-label"));
    expect(rows).toEqual([
      "Fresh tokens per day",
      "Agent time per day",
      "Plans active per day",
      "Friction per day",
      "Cache hit per day",
    ]);
  });

  it("states the dates beside the slider and keeps a date tag over each grip", () => {
    const { container } = mount();
    const dates = container.querySelector(".st-mdates") as HTMLElement;
    const span = { from: dayOf(new Date(2026, 10, 5)), to: dayOf(new Date(2026, 10, 9)) };
    expect(dates.querySelector(".st-mname")?.textContent).toBe(spanText(span));
    expect(dates.querySelector(".st-sub")?.textContent).toBe("5 days");
    expect(dates.querySelector<HTMLElement>(".st-brush")?.dataset.pinned).toBe("true");
    const tags = [...dates.querySelectorAll(".st-brush-tag")].map((tag) => tag.textContent);
    expect(tags).toEqual([dayLabel(new Date(2026, 10, 5)), dayLabel(new Date(2026, 10, 9))]);
  });

  it("runs the band of the dates through every row", () => {
    const { container } = mount();
    const bands = [...container.querySelectorAll<HTMLElement>(".st-mband")];
    expect(bands).toHaveLength(5);
    expect(new Set(bands.map((band) => `${band.style.left} ${band.style.right}`))).toEqual(
      new Set(["30% 20%"]),
    );
    const row = screen.getByRole("img", { name: "Friction per day" });
    const out = [...row.querySelectorAll(".st-day")].map((day) => day.hasAttribute("data-out"));
    expect(out).toEqual([true, true, true, false, false, false, false, false, true, true]);
  });

  it("formats each figure and daily peak for its kind", () => {
    mount();
    for (const text of [formatValue("tokens", 12000), "1h 30m", "3", formatShare(0.25)]) {
      expect(screen.getByText(text)).toBeTruthy();
    }
    expect(screen.getByText("in the dates, daily peak 1h 00m")).toBeTruthy();
    expect(screen.getByText(`in the dates, daily peak ${formatShare(0.5)}`)).toBeTruthy();
  });

  it("sets the first date once, keeping the last", () => {
    const { onParams, first } = mount();
    fireEvent.change(first, { target: { value: "5" } });
    expect(onParams.mock.calls).toEqual([
      [{ ...DEFAULT_PARAMS, from: "2026-11-07", to: "2026-11-09" }],
    ]);
  });

  it("steps the last date with the keyboard", () => {
    const { onParams, last } = mount();
    fireEvent.keyDown(last, { key: "ArrowRight" });
    expect(onParams).toHaveBeenLastCalledWith({
      ...DEFAULT_PARAMS,
      from: "2026-11-05",
      to: "2026-11-10",
    });
    fireEvent.keyDown(last, { key: "End" });
    expect(onParams.mock.lastCall?.[0].to).toBe("2026-11-11");
  });

  it("moves both dates with a drag of the slider's band", () => {
    const { onParams, container } = mount();
    const brush = container.querySelector(".st-brush") as HTMLElement;
    const box = { left: 0, width: 100, top: 0, bottom: 30 } as DOMRect;
    vi.spyOn(brush, "getBoundingClientRect").mockReturnValue(box);
    const band = container.querySelector(".st-brush-band") as HTMLElement;
    fireEvent.pointerDown(band, { pointerId: 1, button: 0, clientX: 50 });
    fireEvent.pointerMove(brush, { pointerId: 1, clientX: 30 });
    fireEvent.pointerUp(brush, { pointerId: 1, clientX: 30 });
    expect(onParams).toHaveBeenLastCalledWith({
      ...DEFAULT_PARAMS,
      from: "2026-11-03",
      to: "2026-11-07",
    });
  });

  it("keeps a first date older than the calendar when only the last handle moves", () => {
    const { onParams, last } = mount(new Date(2025, 0, 1));
    fireEvent.change(last, { target: { value: "9" } });
    expect(onParams).toHaveBeenLastCalledWith({
      ...DEFAULT_PARAMS,
      from: "2025-01-01",
      to: "2026-11-11",
    });
  });
});
