import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import {
  RangeSlider,
  sliderKey,
  type RangeSliderProps,
} from "@/components/statistics/range-slider";

const texts = (size: number) => ({
  text: Array.from({ length: size }, (_, index) => `step ${index}`),
  tag: Array.from({ length: size }, (_, index) => `s${index}`),
});

/// Mounts a brush whose plot is 10px to a position: 310px for 31 days, 240px for 24 hours.
function mount(from: number, to: number, extra: Partial<RangeSliderProps> = {}) {
  const onChange = vi.fn();
  const size = extra.wrap ? 24 : 31;
  const label = extra.wrap ? "hour" : "day";
  const { container } = render(
    <RangeSlider
      first={texts(size)}
      last={texts(size)}
      from={from}
      to={to}
      label={label}
      onChange={onChange}
      {...extra}
    />,
  );
  const root = container.querySelector(".st-brush") as HTMLElement;
  const box = { left: 0, width: size * 10, top: 0, bottom: 72 } as DOMRect;
  vi.spyOn(root, "getBoundingClientRect").mockReturnValue(box);
  const first = screen.getByRole("slider", { name: `First ${label}` }) as HTMLInputElement;
  const last = screen.getByRole("slider", { name: `Last ${label}` }) as HTMLInputElement;
  const bands = () => [...container.querySelectorAll<HTMLElement>(".st-brush-band")];
  const grips = [...container.querySelectorAll<HTMLElement>(".st-brush-grip")];
  return { onChange, root, first, last, bands, grips };
}

/// Presses on `target` at `from` and moves the pointer through each of `to` before letting go.
function drag(root: HTMLElement, target: HTMLElement, from: number, ...to: number[]) {
  fireEvent.pointerDown(target, { pointerId: 1, button: 0, clientX: from, clientY: 60 });
  for (const clientX of to) fireEvent.pointerMove(root, { pointerId: 1, clientX });
  fireEvent.pointerUp(root, { pointerId: 1, clientX: to.at(-1) ?? from });
}

const percent = (value: string) => Number.parseFloat(value);

afterEach(cleanup);

describe("sliderKey", () => {
  it("steps with the arrows, jumps with Home and End and ignores other keys", () => {
    expect(sliderKey("ArrowRight", 3, 6)).toBe(4);
    expect(sliderKey("ArrowUp", 6, 6)).toBe(6);
    expect(sliderKey("ArrowLeft", 3, 6)).toBe(2);
    expect(sliderKey("ArrowDown", 0, 6)).toBe(0);
    expect(sliderKey("Home", 3, 6)).toBe(0);
    expect(sliderKey("End", 3, 6)).toBe(6);
    expect(sliderKey("a", 3, 6)).toBeNull();
  });
});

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

  it("gives each handle the text of its position and its grip the tag", () => {
    const { first, last, root } = mount(5, 20);
    expect(first.getAttribute("aria-valuetext")).toBe("step 5");
    expect(last.getAttribute("aria-valuetext")).toBe("step 20");
    const tags = [...root.querySelectorAll(".st-brush-tag")].map((tag) => tag.textContent);
    expect(tags).toEqual(["s5", "s20"]);
  });

  it("steps a grip with the arrows and jumps it with Home and End", () => {
    const { onChange, first, last } = mount(5, 20);
    expect(fireEvent.keyDown(first, { key: "ArrowRight" })).toBe(false);
    fireEvent.keyDown(last, { key: "ArrowLeft" });
    fireEvent.keyDown(first, { key: "Home" });
    fireEvent.keyDown(last, { key: "End" });
    fireEvent.keyDown(first, { key: "End" });
    expect(onChange.mock.calls).toEqual([
      [6, 20],
      [5, 19],
      [0, 20],
      [5, 30],
      [20, 20],
    ]);
    // A key the slider does not take is left to the browser.
    expect(fireEvent.keyDown(first, { key: "Tab" })).toBe(true);
  });

  it("draws the band from the left edge of the first position to the right edge of the last", () => {
    const { bands, root } = mount(5, 20);
    expect(bands()).toHaveLength(1);
    expect(percent(bands()[0].style.left)).toBeCloseTo((5 / 31) * 100, 3);
    expect(percent(bands()[0].style.right)).toBeCloseTo(100 - (21 / 31) * 100, 3);
    const ends = [...root.querySelectorAll<HTMLElement>(".st-brush-end")];
    expect(percent(ends[0].style.getPropertyValue("--at"))).toBeCloseTo((5 / 31) * 100, 3);
    expect(percent(ends[1].style.getPropertyValue("--at"))).toBeCloseTo((21 / 31) * 100, 3);
  });

  it("moves both ends with a drag of the band and marks the drag", () => {
    const { onChange, root, bands } = mount(5, 20);
    fireEvent.pointerDown(bands()[0], { pointerId: 1, button: 0, clientX: 100 });
    expect(root.dataset.drag).toBe("band");
    fireEvent.pointerMove(root, { pointerId: 1, clientX: 130 });
    fireEvent.pointerUp(root, { pointerId: 1, clientX: 130 });
    expect(onChange.mock.calls).toEqual([[8, 23]]);
    expect(root.dataset.drag).toBeUndefined();
  });

  it("stops a band drag at either end of the axis with the length unchanged", () => {
    const { onChange, root, bands } = mount(5, 20);
    drag(root, bands()[0], 100, 350);
    drag(root, bands()[0], 100, -150);
    expect(onChange.mock.calls).toEqual([
      [15, 30],
      [0, 15],
    ]);
  });

  it("moves one end with a drag of its grip and gives its input the focus", () => {
    const { onChange, root, grips, first } = mount(5, 20);
    // The first grip stands at 50px and the last at 210px, on the outer edges of their slots.
    drag(root, grips[0], 50, 82);
    expect(document.activeElement).toBe(first);
    drag(root, grips[1], 210, 175);
    expect(onChange.mock.calls).toEqual([
      [8, 20],
      [5, 17],
    ]);
  });

  it("takes the nearer grip where the two hit areas overlap", () => {
    const { onChange, root, grips, last } = mount(10, 10);
    // Grips at 100px and 110px: a press at 108px on the first grip's area belongs to the last.
    drag(root, grips[0], 108, 129);
    expect(document.activeElement).toBe(last);
    expect(onChange.mock.calls).toEqual([[10, 12]]);
  });

  it("reports a click on the band as a pick of the position under it", () => {
    const onPick = vi.fn();
    const { onChange, root, bands } = mount(5, 20, { onPick });
    drag(root, bands()[0], 123, 124);
    expect(onPick.mock.calls).toEqual([[12]]);
    expect(onChange).not.toHaveBeenCalled();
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
    fireEvent.keyDown(last, { key: "End" });
    expect(onChange).not.toHaveBeenCalled();
  });

  it("keeps both tags in view when pinned", () => {
    expect(mount(5, 20, { pinned: true }).root.dataset.pinned).toBe("true");
    cleanup();
    expect(mount(5, 20).root.dataset.pinned).toBeUndefined();
  });
});

describe("RangeSlider over a circular axis", () => {
  const wrap = { wrap: true };

  it("lets the first handle pass the last and the last fall behind the first", () => {
    const { onChange, first, last } = mount(9, 17, wrap);
    fireEvent.change(first, { target: { value: "21" } });
    fireEvent.change(last, { target: { value: "3" } });
    expect(onChange.mock.calls).toEqual([
      [21, 17],
      [9, 3],
    ]);
  });

  it("draws a wrapped range as two band parts, open where they run off the axis", () => {
    const { bands, first, last } = mount(21, 3, wrap);
    expect(bands().map((part) => part.dataset.open)).toEqual(["start", "end"]);
    expect(bands().map((part) => percent(part.style.left))).toEqual([0, 87.5]);
    expect(percent(bands()[0].style.right)).toBeCloseTo(100 - (4 / 24) * 100, 3);
    expect(percent(bands()[1].style.right)).toBe(0);
    expect([first.value, last.value]).toEqual(["21", "3"]);
    cleanup();
    expect(mount(3, 21, wrap).bands()).toHaveLength(1);
  });

  it("steps a grip of a one-position range over the place that would mean the whole circle", () => {
    const { onChange, first, last } = mount(5, 5, wrap);
    fireEvent.keyDown(first, { key: "ArrowRight" });
    fireEvent.keyDown(last, { key: "ArrowLeft" });
    expect(onChange.mock.calls).toEqual([
      [7, 5],
      [5, 3],
    ]);
  });

  it("holds a dragged grip of a one-position range until it is clear of the other", () => {
    const { onChange, root, grips } = mount(5, 5, wrap);
    // The last grip stands at 60px. At 50px the ends would meet, so nothing is reported.
    fireEvent.pointerDown(grips[1], { pointerId: 1, button: 0, clientX: 60, clientY: 60 });
    fireEvent.pointerMove(root, { pointerId: 1, clientX: 50 });
    expect(onChange).not.toHaveBeenCalled();
    fireEvent.pointerMove(root, { pointerId: 1, clientX: 40 });
    fireEvent.pointerUp(root, { pointerId: 1, clientX: 40 });
    expect(onChange.mock.calls).toEqual([[5, 3]]);
  });

  it("turns a wrapped range through the ends when either part is dragged", () => {
    const { onChange, root, bands } = mount(21, 3, wrap);
    drag(root, bands()[0], 20, 40);
    drag(root, bands()[1], 220, 170);
    expect(onChange.mock.calls).toEqual([
      [23, 5],
      [16, 22],
    ]);
  });

  it("turns a range through the end of the axis when its band is dragged past it", () => {
    const { onChange, root, bands } = mount(15, 23, wrap);
    drag(root, bands()[0], 200, 220);
    expect(onChange.mock.calls).toEqual([[17, 1]]);
  });

  it("turns a range one step with Page Up and Page Down and leaves the whole circle", () => {
    const { onChange, first, last } = mount(23, 3, wrap);
    fireEvent.keyDown(first, { key: "PageUp" });
    fireEvent.keyDown(last, { key: "PageDown" });
    expect(onChange.mock.calls).toEqual([
      [0, 4],
      [22, 2],
    ]);
    cleanup();
    const whole = mount(0, 23, wrap);
    fireEvent.keyDown(whole.first, { key: "PageUp" });
    expect(whole.onChange).not.toHaveBeenCalled();
  });
});
