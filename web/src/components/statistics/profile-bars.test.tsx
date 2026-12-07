import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { formatValue } from "@/components/statistics/format";
import { ProfileBars } from "@/components/statistics/profile-bars";

const WEEK = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const HOURS = Array.from({ length: 24 }, (_, hour) => `${String(hour).padStart(2, "0")}:00`);

/// Feeds each reported list back into the bars, as the page's parameters do.
function Harness(props: {
  steps: string[];
  label: string;
  initial?: number[];
  onList: (next: number[]) => void;
}) {
  const [list, setList] = useState(props.initial ?? []);
  return (
    <ProfileBars
      heading="heading"
      name="bars"
      bars={props.steps.map((_, index) => ({
        value: index * 1000,
        selected: list.length === 0 || list.includes(index),
      }))}
      steps={props.steps}
      ticks={props.steps}
      label={props.label}
      format={(value) => formatValue("tokens", value)}
      figures={false}
      list={list}
      onList={(next) => {
        setList(next);
        props.onList(next);
      }}
    />
  );
}

const slider = (name: string) => screen.getByRole("slider", { name }) as HTMLInputElement;

afterEach(cleanup);

describe("ProfileBars", () => {
  it("names each bar with its label and value", () => {
    render(<Harness steps={WEEK} label="weekday" onList={vi.fn()} />);
    const name = `Wednesday: ${formatValue("tokens", 2000)}`;
    expect(screen.getByRole("button", { name }).getAttribute("aria-pressed")).toBe("true");
  });

  it("leaves one weekday out on a click from every weekday", () => {
    const onList = vi.fn();
    render(<Harness steps={WEEK} label="weekday" onList={onList} />);
    fireEvent.click(screen.getByRole("button", { name: /^Wednesday/ }));
    expect(onList).toHaveBeenLastCalledWith([0, 1, 3, 4, 5, 6]);
    const wednesday = screen.getByRole("button", { name: /^Wednesday/ });
    expect(wednesday.getAttribute("aria-pressed")).toBe("false");
  });

  it("returns to every weekday when the last left-out one is clicked", () => {
    const onList = vi.fn();
    const initial = [0, 1, 3, 4, 5, 6];
    render(<Harness steps={WEEK} label="weekday" initial={initial} onList={onList} />);
    fireEvent.click(screen.getByRole("button", { name: /^Wednesday/ }));
    expect(onList).toHaveBeenLastCalledWith([]);
  });

  it("sets the hours to the run between the handles, and to none for the whole day", () => {
    const onList = vi.fn();
    render(<Harness steps={HOURS} label="hour" onList={onList} />);
    fireEvent.change(slider("First hour"), { target: { value: "9" } });
    fireEvent.change(slider("Last hour"), { target: { value: "17" } });
    expect(onList).toHaveBeenLastCalledWith([9, 10, 11, 12, 13, 14, 15, 16, 17]);
    fireEvent.change(slider("First hour"), { target: { value: "0" } });
    fireEvent.change(slider("Last hour"), { target: { value: "23" } });
    expect(onList).toHaveBeenLastCalledWith([]);
  });

  it("puts the handles on the first and last selected index of a broken run", () => {
    render(<Harness steps={WEEK} label="weekday" initial={[1, 4]} onList={vi.fn()} />);
    expect(slider("First weekday").value).toBe("1");
    expect(slider("Last weekday").value).toBe("4");
  });

  it("selects the run through midnight when the first handle passes the last", () => {
    const onList = vi.fn();
    render(<Harness steps={HOURS} label="hour" initial={[0, 1, 2, 3]} onList={onList} />);
    fireEvent.change(slider("First hour"), { target: { value: "21" } });
    expect(onList).toHaveBeenLastCalledWith([0, 1, 2, 3, 21, 22, 23]);
    expect(slider("First hour").value).toBe("21");
    expect(slider("Last hour").value).toBe("3");
  });

  it("selects the run from the first handle to midnight and from midnight to the last", () => {
    const onList = vi.fn();
    render(<Harness steps={WEEK} label="weekday" onList={onList} />);
    fireEvent.change(slider("Last weekday"), { target: { value: "0" } });
    fireEvent.change(slider("First weekday"), { target: { value: "4" } });
    expect(onList).toHaveBeenLastCalledWith([0, 4, 5, 6]);
  });

  it("puts the handles on the ends of a wrapped selection and keeps their texts", () => {
    render(
      <Harness steps={HOURS} label="hour" initial={[0, 1, 2, 3, 21, 22, 23]} onList={vi.fn()} />,
    );
    expect(slider("First hour").value).toBe("21");
    expect(slider("Last hour").value).toBe("3");
    expect(slider("First hour").getAttribute("aria-valuetext")).toBe("21:00");
    expect(slider("Last hour").getAttribute("aria-valuetext")).toBe("03:00");
  });

  it("puts the handles on the first and last index when two runs do not meet at midnight", () => {
    render(<Harness steps={HOURS} label="hour" initial={[0, 1, 22, 23, 12]} onList={vi.fn()} />);
    expect(slider("First hour").value).toBe("0");
    expect(slider("Last hour").value).toBe("23");
  });

  it("keeps one index and the whole day", () => {
    const onList = vi.fn();
    render(<Harness steps={HOURS} label="hour" onList={onList} />);
    fireEvent.change(slider("Last hour"), { target: { value: "5" } });
    fireEvent.change(slider("First hour"), { target: { value: "5" } });
    expect(onList).toHaveBeenLastCalledWith([5]);
    fireEvent.change(slider("First hour"), { target: { value: "6" } });
    expect(onList).toHaveBeenLastCalledWith([]);
  });

  it("shows the readout of a bar on focus and on hover, and clears it on leaving", () => {
    render(<Harness steps={HOURS} label="hour" onList={vi.fn()} />);
    const bar = screen.getByRole("button", { name: `14:00: ${formatValue("tokens", 14000)}` });

    expect(screen.getByText("Hover or focus a bar")).toBeTruthy();
    fireEvent.focus(bar);
    expect(
      screen.getByText(formatValue("tokens", 14000), { selector: ".st-readout-total" }),
    ).toBeTruthy();
    expect(screen.getByText("14:00", { selector: ".st-sub" })).toBeTruthy();
    fireEvent.blur(bar);
    expect(screen.getByText("Hover or focus a bar")).toBeTruthy();
    fireEvent.mouseEnter(screen.getByRole("button", { name: /^03:00/ }));
    expect(screen.getByText("03:00", { selector: ".st-sub" })).toBeTruthy();
  });
});
