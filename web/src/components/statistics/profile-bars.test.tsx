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
});
