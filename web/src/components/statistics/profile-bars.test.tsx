import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { formatShare, measureText } from "@/components/statistics/format";
import { HourBars, WeekdayBars } from "@/components/statistics/profile-bars";
import { DEFAULT_PARAMS, type StatsParams } from "@/lib/statistics/params";
import { at, hour, plan, stage, stats, viewOf } from "@/lib/statistics/test-data";

/// Tuesday 17 November from 10:00 to 12:00 and Saturday 14 November at 22:00.
const DATA = stats([
  plan("tuesday", [stage([hour(at(17, 10), 3600), hour(at(17, 11), 1800)])]),
  plan("saturday", [stage([hour(at(14, 22), 1800)])]),
]);

interface HarnessProps {
  chart: "weekday" | "hour";
  initial?: Partial<StatsParams>;
  onParams?: (next: StatsParams) => void;
  height?: number;
  readout?: boolean;
  ticks?: "names" | "letters";
  tickEvery?: number;
}

/// Feeds each reported selection back into the view, as the page's parameters do.
function Harness({ chart, initial, onParams, ...rest }: HarnessProps) {
  const [params, setParams] = useState({ ...DEFAULT_PARAMS, ...initial });
  const Chart = chart === "weekday" ? WeekdayBars : HourBars;
  const report = (next: StatsParams) => {
    setParams(next);
    onParams?.(next);
  };
  return <Chart view={viewOf(DATA, params)} params={params} onParams={report} {...rest} />;
}

function mount(props: HarnessProps) {
  const onParams = vi.fn();
  const { container } = render(<Harness onParams={onParams} {...props} />);
  const key = props.chart === "weekday" ? "weekdays" : "hours";
  const list = () => onParams.mock.lastCall?.[0][key] as number[] | undefined;
  const value = () => container.querySelector(".st-brushed-value")?.textContent;
  return { container, list, value, onParams };
}

const slider = (name: string) => screen.getByRole("slider", { name }) as HTMLInputElement;
const without = (size: number, ...out: number[]) =>
  Array.from({ length: size }, (_, index) => index).filter((index) => !out.includes(index));

afterEach(cleanup);

describe("WeekdayBars and HourBars", () => {
  it("names the group with the measure and each bar with its full name and value", () => {
    mount({ chart: "weekday" });
    const view = viewOf(DATA);
    const tuesday = `Tuesday: ${measureText(view)(view.byWeekday[1].value)}`;
    expect(screen.getByRole("group", { name: "Weekdays by fresh tokens" })).toBeTruthy();
    expect(screen.getByRole("button", { name: tuesday }).getAttribute("aria-pressed")).toBe("true");
    cleanup();
    mount({ chart: "hour" });
    expect(screen.getByRole("group", { name: "Hours of the day by fresh tokens" })).toBeTruthy();
    expect(screen.getAllByRole("button", { name: /^\d\d:00: / })).toHaveLength(24);
  });

  it("leaves one weekday out on a click and returns to every weekday on the next", () => {
    const { list } = mount({ chart: "weekday" });
    fireEvent.click(screen.getByRole("button", { name: /^Wednesday/ }));
    expect(list()).toEqual([0, 1, 3, 4, 5, 6]);
    const wednesday = screen.getByRole("button", { name: /^Wednesday/ });
    expect(wednesday.getAttribute("aria-pressed")).toBe("false");
    fireEvent.click(wednesday);
    expect(list()).toEqual([]);
  });

  it("toggles the bar under a click on the band", () => {
    const { container, list } = mount({ chart: "weekday", initial: { weekdays: [0, 1, 2, 3, 4] } });
    const brush = container.querySelector(".st-brush") as HTMLElement;
    const box = { left: 0, width: 70, top: 0, bottom: 72 } as DOMRect;
    vi.spyOn(brush, "getBoundingClientRect").mockReturnValue(box);
    const band = container.querySelector(".st-brush-band") as HTMLElement;
    fireEvent.pointerDown(band, { pointerId: 1, button: 0, clientX: 25 });
    fireEvent.pointerUp(brush, { pointerId: 1, clientX: 25 });
    expect(list()).toEqual([0, 1, 3, 4]);
  });

  it("sets the hours to the run between the grips, and to none for the whole day", () => {
    const { list, value } = mount({ chart: "hour" });
    expect(value()).toBe("all day");
    fireEvent.change(slider("First hour"), { target: { value: "9" } });
    fireEvent.change(slider("Last hour"), { target: { value: "17" } });
    expect(list()).toEqual([9, 10, 11, 12, 13, 14, 15, 16, 17]);
    expect(value()).toBe("09:00–18:00");
    fireEvent.change(slider("First hour"), { target: { value: "0" } });
    fireEvent.change(slider("Last hour"), { target: { value: "23" } });
    expect(list()).toEqual([]);
  });

  it("reads each grip as the edge of its hour: from its start, until its end", () => {
    mount({ chart: "hour", initial: { hours: [9, 10, 11] } });
    expect(slider("First hour").getAttribute("aria-valuetext")).toBe("from 09:00");
    expect(slider("Last hour").getAttribute("aria-valuetext")).toBe("until 12:00");
    cleanup();
    mount({ chart: "weekday", initial: { weekdays: [0, 1, 2, 3, 4] } });
    expect(slider("Last weekday").getAttribute("aria-valuetext")).toBe("Friday");
  });

  it("puts the grips on the first and last selected index of a broken run", () => {
    mount({ chart: "weekday", initial: { weekdays: [1, 4] } });
    expect(slider("First weekday").value).toBe("1");
    expect(slider("Last weekday").value).toBe("4");
    cleanup();
    mount({ chart: "hour", initial: { hours: [0, 1, 12, 22, 23] } });
    expect(slider("First hour").value).toBe("0");
    expect(slider("Last hour").value).toBe("23");
  });

  it("selects the run through midnight when the first grip passes the last", () => {
    const { container, list, value } = mount({ chart: "hour", initial: { hours: [0, 1, 2, 3] } });
    fireEvent.change(slider("First hour"), { target: { value: "21" } });
    expect(list()).toEqual([0, 1, 2, 3, 21, 22, 23]);
    expect(value()).toBe("21:00–04:00");
    expect(slider("First hour").value).toBe("21");
    expect(slider("Last hour").value).toBe("3");
    expect(slider("First hour").getAttribute("aria-valuetext")).toBe("from 21:00");
    expect(slider("Last hour").getAttribute("aria-valuetext")).toBe("until 04:00");
    // One band part at each end of the axis.
    expect(container.querySelectorAll(".st-brush-band")).toHaveLength(2);
  });

  it("selects the run through the weekend when the last weekday grip falls behind the first", () => {
    const { list, value } = mount({ chart: "weekday", initial: { weekdays: [4, 5, 6] } });
    fireEvent.change(slider("Last weekday"), { target: { value: "0" } });
    expect(list()).toEqual([0, 4, 5, 6]);
    expect(value()).toBe("Fri–Mon");
  });

  it("keeps a one-hour selection one hour, and steps its grip past the whole day", () => {
    const { list } = mount({ chart: "hour" });
    fireEvent.change(slider("Last hour"), { target: { value: "5" } });
    fireEvent.change(slider("First hour"), { target: { value: "5" } });
    expect(list()).toEqual([5]);
    // One step right would put the first grip where the last ends: every hour. It goes on to
    // 07:00, and the selection runs from there through midnight to 06:00.
    fireEvent.keyDown(slider("First hour"), { key: "ArrowRight" });
    expect(list()).toEqual(without(24, 6));
    expect(slider("First hour").value).toBe("7");
  });

  it("offers All week only while a weekday is left out, and clears to every weekday", () => {
    const { list, value } = mount({ chart: "weekday" });
    expect(value()).toBe("all week");
    expect(screen.queryByRole("button", { name: "All week" })).toBeNull();
    fireEvent.change(slider("Last weekday"), { target: { value: "4" } });
    expect(value()).toBe("Mon–Fri");
    fireEvent.click(screen.getByRole("button", { name: "All week" }));
    expect(list()).toEqual([]);
    expect(screen.queryByRole("button", { name: "All week" })).toBeNull();
    // The focus does not fall to the page when the action leaves.
    expect(document.activeElement).toBe(slider("First weekday"));
  });

  it("offers All day only while an hour is left out, and clears to the whole day", () => {
    const { list } = mount({ chart: "hour", initial: { hours: [21, 22, 23, 0, 1] } });
    fireEvent.click(screen.getByRole("button", { name: "All day" }));
    expect(list()).toEqual([]);
    expect(screen.queryByRole("button", { name: "All day" })).toBeNull();
    expect(document.activeElement).toBe(slider("First hour"));
  });

  it("puts the bar under the focus or the pointer in the heading, then the selection again", () => {
    const { container, value } = mount({ chart: "weekday" });
    const view = viewOf(DATA);
    const figure = (index: number) => measureText(view)(view.byWeekday[index].value);
    const tuesday = screen.getByRole("button", { name: /^Tuesday/ });
    fireEvent.focus(tuesday);
    expect(value()).toBe(`Tue: ${figure(1)}`);
    expect(tuesday.hasAttribute("data-active")).toBe(true);
    fireEvent.blur(tuesday);
    expect(value()).toBe("all week");

    const chart = container.querySelector(".st-brushed-chart") as HTMLElement;
    vi.spyOn(chart, "getBoundingClientRect").mockReturnValue({ left: 0, width: 70 } as DOMRect);
    fireEvent.pointerMove(chart, { clientX: 55, buttons: 0 });
    expect(value()).toBe(`Sat: ${figure(5)}`);
    // A held button is a drag: the heading follows the selection.
    fireEvent.pointerMove(chart, { clientX: 55, buttons: 1 });
    expect(value()).toBe("all week");
    fireEvent.pointerMove(chart, { clientX: 15, buttons: 0 });
    fireEvent.pointerLeave(chart);
    expect(value()).toBe("all week");
  });

  describe("keyboard", () => {
    const bars = () =>
      within(screen.getByRole("group", { name: /^(Weekdays|Hours of the day) by/ })).getAllByRole(
        "button",
      );
    const stops = () => bars().filter((bar) => bar.tabIndex === 0);

    it("makes each group of bars one tab stop, on the first selected bar", () => {
      mount({ chart: "weekday", initial: { weekdays: [2, 3] } });
      expect(stops()).toEqual([bars()[2]]);
      cleanup();

      mount({ chart: "hour" });
      expect(bars()).toHaveLength(24);
      expect(stops()).toEqual([bars()[0]]);
      // Every other bar is still reachable, by arrow, so it is out of the Tab order only.
      expect(bars().filter((bar) => bar.tabIndex === -1)).toHaveLength(23);
    });

    it("moves the stop and the focus between bars with the arrows, Home and End", () => {
      mount({ chart: "hour" });
      bars()[0].focus();

      fireEvent.keyDown(bars()[0], { key: "ArrowRight" });
      expect(document.activeElement).toBe(bars()[1]);
      expect(stops()).toEqual([bars()[1]]);

      fireEvent.keyDown(bars()[1], { key: "ArrowRight" });
      fireEvent.keyDown(bars()[2], { key: "ArrowLeft" });
      expect(document.activeElement).toBe(bars()[1]);

      fireEvent.keyDown(bars()[1], { key: "End" });
      expect(document.activeElement).toBe(bars()[23]);
      fireEvent.keyDown(bars()[23], { key: "ArrowRight" });
      expect(document.activeElement).toBe(bars()[23]);
      fireEvent.keyDown(bars()[23], { key: "Home" });
      expect(document.activeElement).toBe(bars()[0]);
    });

    it("keeps the stop on the bar last focused when the focus leaves and returns", () => {
      mount({ chart: "weekday" });
      bars()[0].focus();
      fireEvent.keyDown(bars()[0], { key: "ArrowRight" });
      fireEvent.keyDown(bars()[1], { key: "ArrowRight" });

      bars()[2].blur();

      expect(stops()).toEqual([bars()[2]]);
    });

    it("leaves Enter and Space to the button, and a moved focus selects nothing", () => {
      const { list } = mount({ chart: "weekday" });
      bars()[0].focus();

      fireEvent.keyDown(bars()[0], { key: "ArrowRight" });
      expect(list()).toBeUndefined();

      const toggled = fireEvent.keyDown(bars()[1], { key: " " });
      expect(toggled).toBe(true);
      fireEvent.click(bars()[1]);
      expect(list()).toEqual(without(7, 1));
    });
  });

  it("prints the selection's total and share under the chart when asked", () => {
    const view = viewOf(DATA, { weekdays: [0, 1, 2, 3, 4] });
    const chosen = view.byWeekday[1].value;
    const share = formatShare(chosen / (chosen + view.byWeekday[5].value));
    const { container } = mount({
      chart: "weekday",
      initial: { weekdays: [0, 1, 2, 3, 4] },
      readout: true,
    });
    const read = () => container.querySelector(".st-brushed-read")?.textContent;
    expect(read()).toBe(`${measureText(view)(chosen)} fresh tokens on Mon–Fri, ${share}`);
    fireEvent.click(screen.getByRole("button", { name: "All week" }));
    expect(read()).toMatch(/ fresh tokens all week$/);
    cleanup();
    const hours = mount({ chart: "hour", initial: { hours: [10, 11] }, readout: true });
    expect(hours.container.querySelector(".st-brushed-read")?.textContent).toMatch(
      / fresh tokens in 10:00–12:00, \d+%$/,
    );
    cleanup();
    expect(mount({ chart: "hour" }).container.querySelector(".st-brushed-read")).toBeNull();
  });

  it("takes its height and its tick density", () => {
    const ticks = (container: HTMLElement) =>
      [...container.querySelectorAll(".st-ticks > span")].map((tick) => tick.textContent);
    const compact = mount({ chart: "weekday", ticks: "letters" }).container;
    expect(compact.querySelector<HTMLElement>(".st-prof")?.style.height).toBe("72px");
    expect(ticks(compact)).toEqual(["M", "T", "W", "T", "F", "S", "S"]);
    cleanup();
    const tall = mount({ chart: "hour", height: 150, tickEvery: 3 }).container;
    expect(tall.querySelector<HTMLElement>(".st-prof")?.style.height).toBe("150px");
    expect(ticks(tall).filter(Boolean)).toEqual(["00", "03", "06", "09", "12", "15", "18", "21"]);
    cleanup();
    const sparse = ticks(mount({ chart: "hour" }).container);
    expect(sparse.filter(Boolean)).toEqual(["00", "06", "12", "18"]);
  });
});
