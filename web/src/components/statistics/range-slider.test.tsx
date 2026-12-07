import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { RangeSlider } from "@/components/statistics/range-slider";

const STEPS = Array.from({ length: 31 }, (_, index) => `step ${index}`);

function mount(from: number, to: number) {
  const onChange = vi.fn();
  render(<RangeSlider steps={STEPS} from={from} to={to} label="day" onChange={onChange} />);
  const first = screen.getByRole("slider", { name: "First day" }) as HTMLInputElement;
  const last = screen.getByRole("slider", { name: "Last day" }) as HTMLInputElement;
  return { onChange, first, last };
}

/// Drags the filled span by `pixels` on a track 300px wide, 10px to a step.
function drag(pixels: number) {
  const grip = screen.getByTitle("Drag to move the whole range");
  vi.spyOn(grip.parentElement as HTMLElement, "getBoundingClientRect").mockReturnValue({
    width: 300,
  } as DOMRect);
  fireEvent.pointerDown(grip, { pointerId: 1, button: 0, clientX: 100 });
  fireEvent.pointerMove(grip, { pointerId: 1, clientX: 100 + pixels });
  fireEvent.pointerUp(grip, { pointerId: 1 });
}

afterEach(cleanup);

describe("RangeSlider", () => {
  it("reports a new first position and leaves the last", () => {
    const { onChange, first } = mount(5, 20);
    fireEvent.change(first, { target: { value: "8" } });
    expect(onChange.mock.calls).toEqual([[8, 20]]);
  });

  it("stops either handle at the other", () => {
    const { onChange, first, last } = mount(5, 20);
    fireEvent.change(first, { target: { value: "25" } });
    fireEvent.change(last, { target: { value: "2" } });
    expect(onChange.mock.calls).toEqual([
      [20, 20],
      [5, 5],
    ]);
  });

  it("gives each handle the text of its position", () => {
    const { first, last } = mount(5, 20);
    expect(first.getAttribute("aria-valuetext")).toBe("step 5");
    expect(last.getAttribute("aria-valuetext")).toBe("step 20");
  });

  it("moves both ends with a drag of the span", () => {
    const { onChange } = mount(5, 20);
    drag(30);
    expect(onChange.mock.calls).toEqual([[8, 23]]);
  });

  it("stops a drag at either end of the track with the length unchanged", () => {
    const { onChange } = mount(5, 20);
    drag(250);
    drag(-250);
    expect(onChange.mock.calls).toEqual([
      [15, 30],
      [0, 15],
    ]);
  });

  it("moves both ends one step with Page Up and Page Down on either handle", () => {
    const { onChange, first, last } = mount(5, 20);
    fireEvent.keyDown(first, { key: "PageUp" });
    fireEvent.keyDown(last, { key: "PageDown" });
    expect(onChange.mock.calls).toEqual([
      [6, 21],
      [4, 19],
    ]);
  });

  it("reports nothing when the range is already at the end it is pushed to", () => {
    const { onChange, last } = mount(15, 30);
    fireEvent.keyDown(last, { key: "PageUp" });
    expect(onChange).not.toHaveBeenCalled();
  });
});

describe("RangeSlider over a circular track", () => {
  const HOURS = Array.from({ length: 24 }, (_, hour) => `${String(hour).padStart(2, "0")}:00`);

  function mountWrapped(from: number, to: number) {
    const onChange = vi.fn();
    render(<RangeSlider steps={HOURS} from={from} to={to} label="hour" wrap onChange={onChange} />);
    const first = screen.getByRole("slider", { name: "First hour" }) as HTMLInputElement;
    const last = screen.getByRole("slider", { name: "Last hour" }) as HTMLInputElement;
    return { onChange, first, last };
  }

  /// Drags the first fill part by `pixels` on a track 300px wide, 300/23 pixels to a step.
  function dragPart(index: number, pixels: number) {
    const grip = screen.getAllByTitle("Drag to move the whole range")[index];
    vi.spyOn(grip.parentElement as HTMLElement, "getBoundingClientRect").mockReturnValue({
      width: 300,
    } as DOMRect);
    fireEvent.pointerDown(grip, { pointerId: 1, button: 0, clientX: 100 });
    fireEvent.pointerMove(grip, { pointerId: 1, clientX: 100 + pixels });
    fireEvent.pointerUp(grip, { pointerId: 1 });
  }

  it("lets the first handle pass the last and the last fall behind the first", () => {
    const { onChange, first, last } = mountWrapped(9, 17);
    fireEvent.change(first, { target: { value: "21" } });
    fireEvent.change(last, { target: { value: "3" } });
    expect(onChange.mock.calls).toEqual([
      [21, 17],
      [9, 3],
    ]);
  });

  it("keeps the names and texts of the handles of a wrapped range", () => {
    const { first, last } = mountWrapped(21, 3);
    expect(first.getAttribute("aria-valuetext")).toBe("21:00");
    expect(last.getAttribute("aria-valuetext")).toBe("03:00");
    expect(first.value).toBe("21");
    expect(last.value).toBe("3");
  });

  it("fills both ends of the track for a wrapped range and one stretch otherwise", () => {
    mountWrapped(21, 3);
    const parts = screen.getAllByTitle("Drag to move the whole range");
    const percent = (value: string) => Number.parseFloat(value);
    expect(parts.map((part) => percent(part.style.left))).toEqual([0, expect.closeTo(91.304, 2)]);
    expect(parts.map((part) => percent(part.style.width))).toEqual([
      expect.closeTo(13.043, 2),
      expect.closeTo(8.696, 2),
    ]);
    cleanup();
    mountWrapped(3, 21);
    expect(screen.getAllByTitle("Drag to move the whole range")).toHaveLength(1);
  });

  it("turns a wrapped range through the ends when either part is dragged", () => {
    const { onChange } = mountWrapped(21, 3);
    dragPart(0, 30);
    dragPart(1, -60);
    expect(onChange.mock.calls).toEqual([
      [23, 5],
      [16, 22],
    ]);
  });

  it("turns a wrapped range one step with Page Up and Page Down", () => {
    const { onChange, first, last } = mountWrapped(23, 3);
    fireEvent.keyDown(first, { key: "PageUp" });
    fireEvent.keyDown(last, { key: "PageDown" });
    expect(onChange.mock.calls).toEqual([
      [0, 4],
      [22, 2],
    ]);
  });

  it("still stops a range that does not wrap at the ends of the track", () => {
    const { onChange } = mountWrapped(15, 23);
    dragPart(0, 250);
    expect(onChange).not.toHaveBeenCalled();
  });

  it("clamps the handles of a track that does not wrap", () => {
    const { onChange, first } = mount(5, 20);
    fireEvent.change(first, { target: { value: "25" } });
    expect(onChange.mock.calls).toEqual([[20, 20]]);
  });
});
