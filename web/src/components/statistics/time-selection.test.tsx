import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { TimeSelection } from "@/components/statistics/time-selection";
import { DEFAULT_PARAMS } from "@/lib/statistics/params";
import { at, hour, model, plan, stage, stats, viewOf } from "@/lib/statistics/test-data";
import type { StatsView } from "@/lib/statistics/view";

const bars = (count: number) => Array.from({ length: count }, () => ({ value: 0, selected: true }));

const VIEW = {
  unit: "tokens",
  unitLabel: "Fresh tokens",
  window: { from: new Date(2026, 10, 3), to: new Date(2026, 10, 3), days: 1, preset: null },
  selection: {
    label: "3 Nov · every weekday · all day",
    weekdays: Array<boolean>(7).fill(true),
    hours: Array<boolean>(24).fill(true),
  },
  calendar: { max: 0, days: [] },
  byWeekday: bars(7),
  byHour: bars(24),
} as unknown as StatsView;

function mount() {
  const onParams = vi.fn();
  render(<TimeSelection view={VIEW} params={DEFAULT_PARAMS} onParams={onParams} />);
  return onParams;
}

afterEach(cleanup);

describe("TimeSelection", () => {
  it("states the selection and names the two bar groups with the measure", () => {
    mount();
    expect(screen.getByText("3 Nov · every weekday · all day")).toBeTruthy();
    expect(screen.getByRole("group", { name: "Weekdays by fresh tokens" })).toBeTruthy();
    expect(screen.getByRole("group", { name: "Hours of the day by fresh tokens" })).toBeTruthy();
  });

  it("draws each selection on its chart, at the card's height and with a readout", () => {
    const view = viewOf(stats([plan("tuesday", [stage([hour(at(17, 10), 3600)])])]), {
      weekdays: [0, 1, 2, 3, 4],
      hours: [9, 10, 11],
    });
    const { container } = render(
      <TimeSelection view={view} params={DEFAULT_PARAMS} onParams={vi.fn()} />,
    );
    const plots = [...container.querySelectorAll<HTMLElement>(".st-prof")];
    expect(plots.map((plot) => plot.style.height)).toEqual(["150px", "150px"]);
    expect(container.querySelectorAll(".st-brush-band")).toHaveLength(2);
    const reads = [...container.querySelectorAll(".st-brushed-read")].map((n) => n.textContent);
    expect(reads[0]).toMatch(/ fresh tokens on Mon–Fri, 100%$/);
    expect(reads[1]).toMatch(/ fresh tokens in 09:00–12:00, 100%$/);
    expect(screen.getByRole("button", { name: "All week" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "All day" })).toBeTruthy();
  });

  it("writes a weekday click to the weekdays and an hour click to the hours", () => {
    const onParams = mount();
    fireEvent.click(screen.getByRole("button", { name: /^Sunday/ }));
    expect(onParams).toHaveBeenLastCalledWith({
      ...DEFAULT_PARAMS,
      weekdays: [0, 1, 2, 3, 4, 5],
    });
    fireEvent.click(screen.getByRole("button", { name: /^00:00/ }));
    expect(onParams).toHaveBeenLastCalledWith({
      ...DEFAULT_PARAMS,
      hours: Array.from({ length: 23 }, (_, index) => index + 1),
    });
  });

  it("dashes a weekday used only by a model without a rate, never zero dollars", () => {
    const data = stats([
      plan("tuesday", [stage([hour(at(17, 10), 3600)])], [model("priced")]),
      plan("saturday", [stage([hour(at(14, 22), 1800)])], [model("unrated")]),
    ]);
    const rates = { priced: { input: 1, cache_write: 1, cache_read: 1, output: 1 } };
    const view = viewOf(data, { unit: "cost", weekdays: [0, 1, 2, 3, 4] }, rates);

    render(<TimeSelection view={view} params={DEFAULT_PARAMS} onParams={vi.fn()} />);

    expect(screen.getByRole("button", { name: "Saturday: —" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Saturday: $0.00" })).toBeNull();
  });
});
