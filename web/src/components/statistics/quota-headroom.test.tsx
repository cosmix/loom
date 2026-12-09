import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { at, stats, viewOf } from "@/lib/statistics/test-data";
import type { StatsView } from "@/lib/statistics/view";

import { QuotaHeadroom } from "./quota-headroom";

afterEach(cleanup);

const point = (day: number, usedPercent: number, reset = false) => ({
  at: at(day, 12),
  usedPercent,
  reset,
});

function series(provider: string, points: StatsView["quota"][number]["points"]) {
  const latest = points.at(-1)?.usedPercent ?? null;
  return { provider, plan: null, points, medianPeak: 71.4, tightWindows: 1, latest };
}

function view(quota: StatsView["quota"]): StatsView {
  return { ...viewOf(stats([])), quota };
}

describe("QuotaHeadroom", () => {
  it("draws one chart per provider with its figures", () => {
    const points = [point(10, 20), point(11, 40)];
    render(<QuotaHeadroom view={view([series("claude", points), series("codex", points)])} />);

    expect(screen.getAllByRole("img").map((img) => img.getAttribute("aria-label"))).toEqual([
      "Claude seven-day quota used over the selected dates: 2 readings, 0 resets, latest 40%",
      "Codex seven-day quota used over the selected dates: 2 readings, 0 resets, latest 40%",
    ]);
    expect(screen.getAllByText("71%")).toHaveLength(2);
  });

  it("leads with the headroom left, and supports it with the used share and its time", () => {
    const points = [point(10, 20), point(11, 12.6)];
    const { container } = render(<QuotaHeadroom view={view([series("claude", points)])} />);

    const lead = container.querySelector(".st-quota-lead") as HTMLElement;
    expect(lead.querySelector(".st-quota-now")?.textContent).toBe("87%");
    expect(lead.querySelector(".st-quota-left")?.textContent).toBe("left of the seven-day quota");
    expect(lead.querySelector(".st-sub")?.textContent).toMatch(
      /^13% used at the latest reading, .*12:00$/,
    );
    // The lead is the first figure of the provider after its heading line.
    expect(lead.previousElementSibling?.className).toBe("st-quota-head");
  });

  it("leaves nothing, never a negative share, when a reading is past the whole quota", () => {
    const points = [point(10, 96), point(11, 104)];
    const { container } = render(<QuotaHeadroom view={view([series("claude", points)])} />);

    expect(container.querySelector(".st-quota-now")?.textContent).toBe("0%");
  });

  it("keeps the median peak and the tight windows on the provider's heading line", () => {
    const points = [point(10, 20), point(11, 40)];
    const { container } = render(<QuotaHeadroom view={view([series("claude", points)])} />);

    const head = container.querySelector(".st-quota-head") as HTMLElement;
    expect(head.querySelector("h4")?.textContent?.trim()).toBe("Claude");
    const figures = [...head.querySelectorAll("dl > div")].map((row) => row.textContent);
    expect(figures).toEqual(["Median peak before reset71%", "Windows at 90% or above1"]);
  });

  it("says what the chart covers and what does not apply to it", () => {
    render(<QuotaHeadroom view={view([])} />);

    expect(
      screen.getByText(
        "Seven-day quota used over the selected dates. The weekday, hour and project selection does not apply.",
      ),
    ).toBeTruthy();
  });

  it("breaks the line at a reset and marks it", () => {
    const points = [point(10, 40), point(11, 90), point(12, 5, true), point(13, 12)];
    const { container } = render(<QuotaHeadroom view={view([series("claude", points)])} />);

    const lines = container.querySelectorAll(".st-quota-line");
    expect(lines).toHaveLength(2);
    // The second run starts at its own level (5% used is 95 units down), not at the old peak.
    expect(lines[1].getAttribute("d")).toMatch(/^M[\d.]+ 95\.0 L[\d.]+ 88\.0$/);
    expect(container.querySelectorAll(".st-quota-area")).toHaveLength(2);
    expect(container.querySelectorAll(".st-quota-reset")).toHaveLength(1);
  });

  it("labels the first reset mark only, and turns the label inward near the right edge", () => {
    const early = [point(1, 40), point(2, 5, true), point(9, 60), point(10, 4, true), point(11, 9)];
    const first = render(<QuotaHeadroom view={view([series("claude", early)])} />).container;
    const marks = [...first.querySelectorAll(".st-quota-reset")].map((mark) => mark.textContent);
    expect(marks).toEqual(["reset", ""]);
    expect(first.querySelector(".st-quota-reset-label")?.hasAttribute("data-flip")).toBe(false);
    cleanup();

    const late = [point(18, 40), point(19, 5, true), point(20, 9)];
    const second = render(<QuotaHeadroom view={view([series("claude", late)])} />).container;
    expect(second.querySelector(".st-quota-reset-label")?.hasAttribute("data-flip")).toBe(true);
  });

  it("labels the tight zone on the chart, the axis at 0, 50 and 100, and draws no key", () => {
    const { container } = render(
      <QuotaHeadroom view={view([series("claude", [point(10, 20), point(11, 40)])])} />,
    );

    const zone = container.querySelector<HTMLElement>(".st-quota-zone");
    expect(zone?.style.height).toBe("10%");
    const label = container.querySelector(".st-quota-zone-label");
    expect(label?.textContent).toBe("tight, 90% and up");
    const labels = [...container.querySelectorAll(".st-gridline-label")].map((n) => n.textContent);
    expect(labels).toEqual(["100%", "50%", "0%"]);
    expect(container.querySelector(".st-legend, [class*='quota-key']")).toBeNull();
  });

  it("reads one reading at a time from the keyboard", () => {
    const points = [point(10, 20), point(11, 40), point(12, 95)];
    const { container } = render(<QuotaHeadroom view={view([series("claude", points)])} />);
    const slider = screen.getByRole("slider", { name: "Claude readings" });
    const left = () => container.querySelector(".st-quota-now")?.textContent;

    fireEvent.focus(slider);
    expect(slider.getAttribute("aria-valuenow")).toBe("3");
    expect(slider.getAttribute("aria-valuetext")).toMatch(/, 95% used$/);
    expect(left()).toBe("5%");

    fireEvent.keyDown(slider, { key: "ArrowLeft" });
    expect(slider.getAttribute("aria-valuetext")).toMatch(/, 40% used$/);
    expect(left()).toBe("60%");
    expect(screen.getByText(/^40% used at .*12:00$/)).toBeTruthy();

    fireEvent.keyDown(slider, { key: "Home" });
    expect(slider.getAttribute("aria-valuenow")).toBe("1");
    fireEvent.keyDown(slider, { key: "End" });
    expect(slider.getAttribute("aria-valuenow")).toBe("3");

    fireEvent.blur(slider);
    expect(screen.getByText(/^95% used at the latest reading, /)).toBeTruthy();
  });

  it("reads the reading nearest the pointer", () => {
    const points = [point(10, 20), point(11, 40), point(12, 95)];
    const { container } = render(<QuotaHeadroom view={view([series("claude", points)])} />);
    const slider = screen.getByRole("slider");
    slider.getBoundingClientRect = () => ({ left: 0, width: 100 }) as DOMRect;

    // The default window is 22 October to 20 November: noon on the 10th, 11th and 12th of
    // November falls 65, 68 and 72 percent along it.
    fireEvent.mouseMove(slider, { clientX: 69 });
    expect(container.querySelector(".st-quota-dot")).not.toBeNull();
    expect(container.querySelector(".st-quota-now")?.textContent).toBe("60%");
    expect(screen.queryByText(/latest reading/)).toBeNull();

    fireEvent.mouseLeave(slider);
    expect(container.querySelector(".st-quota-dot")).toBeNull();
  });

  it("notes a provider with fewer than two readings", () => {
    render(<QuotaHeadroom view={view([series("codex", [point(10, 40)])])} />);

    expect(screen.getByText("Fewer than two Codex readings in the selected dates.")).toBeTruthy();
    expect(screen.queryByRole("img")).toBeNull();
    expect(screen.queryByRole("slider")).toBeNull();
  });

  it("says so when no provider has a reading", () => {
    render(<QuotaHeadroom view={view([])} />);

    expect(screen.getByText("No quota readings in the selected dates.")).toBeTruthy();
  });
});

describe("QuotaHeadroom when the window narrows", () => {
  it("falls back to the latest reading when the one under the cursor is gone", () => {
    const three = [point(10, 20), point(11, 40), point(12, 95)];
    const two = three.slice(0, 2);
    const { container, rerender } = render(
      <QuotaHeadroom view={view([series("claude", three)])} />,
    );
    const slider = screen.getByRole("slider", { name: "Claude readings" });
    fireEvent.focus(slider);
    fireEvent.keyDown(slider, { key: "End" });
    expect(container.querySelector(".st-quota-now")?.textContent).toBe("5%");

    rerender(<QuotaHeadroom view={view([series("claude", two)])} />);

    expect(container.querySelector(".st-quota-now")?.textContent).toBe("60%");
    expect(screen.getByText(/^40% used at the latest reading, /)).toBeTruthy();
    expect(container.querySelector(".st-quota-dot")).toBeNull();
  });
});
