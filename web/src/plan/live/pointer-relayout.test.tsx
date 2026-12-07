// A still mouse over a document whose layout changes (a summary opening or folding) is
// re-measured: the text under it moved, so the sample sent before names text it left.
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import type { ReadingAnchor } from "./pointer-anchors";
import { SAMPLE_INTERVAL_MS } from "./pointer-frames";
import { trackPointer } from "./pointer-input";
import { forgetTextLayout, layOutText } from "./pointer-text-harness";

const view: ReadingAnchor = { mode: "document", path: "product/alpha/index.md", column: null };

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  cleanup();
  forgetTextLayout();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

/** A reading root whose text starts at the top; `shift` moves it down and touches the DOM. */
function reading() {
  render(
    <div data-testid="reading">
      <span data-src="0">Alpha Beta</span>
    </div>,
  );
  const root = screen.getByTestId("reading");
  const text = layOutText(root, { left: 0, top: 0, width: 200, char: 10, line: 20 });
  const shift = async (top: number) => {
    text.relayout({ top });
    root.append(document.createElement("i"));
    // The observers report on a microtask and a frame.
    await vi.advanceTimersByTimeAsync(20);
  };
  return { root, shift, span: screen.getByText("Alpha Beta") };
}

/** The mouse at 52,10: over the space after "Alpha", a tenth of a line past its left edge. */
const move = (span: HTMLElement) =>
  fireEvent.pointerMove(span, { clientX: 52, clientY: 10, pointerType: "mouse" });

it("test_a_layout_change_under_a_still_mouse_offers_a_sample_against_the_new_layout", async () => {
  const { root, shift, span } = reading();
  const offer = vi.fn();
  const untrack = trackPointer(root, () => view, offer);
  move(span);
  expect(offer).toHaveBeenLastCalledWith(expect.objectContaining({ at: { x: 0.1, y: 0.5 } }));
  offer.mockClear();

  await vi.advanceTimersByTimeAsync(SAMPLE_INTERVAL_MS);
  await shift(4);
  expect(offer).toHaveBeenCalledOnce();
  expect(offer).toHaveBeenLastCalledWith(expect.objectContaining({ at: { x: 0.1, y: 0.3 } }));
  untrack();
});

it("test_layout_changes_inside_one_interval_end_in_one_sample_of_the_last_layout", async () => {
  const { root, shift, span } = reading();
  const offer = vi.fn();
  const untrack = trackPointer(root, () => view, offer);
  move(span);
  offer.mockClear();

  await shift(4);
  await shift(8);
  expect(offer).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(SAMPLE_INTERVAL_MS);
  expect(offer).toHaveBeenCalledOnce();
  expect(offer).toHaveBeenLastCalledWith(expect.objectContaining({ at: { x: 0.1, y: 0.1 } }));
  untrack();
});

it("test_a_layout_change_with_no_mouse_over_the_document_offers_nothing", async () => {
  const { root, shift, span } = reading();
  const offer = vi.fn();
  const untrack = trackPointer(root, () => view, offer);
  await shift(4);
  await vi.advanceTimersByTimeAsync(SAMPLE_INTERVAL_MS);
  expect(offer).not.toHaveBeenCalled();

  move(span);
  offer.mockClear();
  fireEvent.pointerLeave(root, { pointerType: "mouse" });
  await vi.advanceTimersByTimeAsync(SAMPLE_INTERVAL_MS);
  await shift(8);
  await vi.advanceTimersByTimeAsync(SAMPLE_INTERVAL_MS);
  expect(offer).not.toHaveBeenCalled();
  untrack();
});

it("test_untracking_stops_the_layout_watch", async () => {
  const { root, shift, span } = reading();
  const offer = vi.fn();
  const untrack = trackPointer(root, () => view, offer);
  move(span);
  untrack();
  offer.mockClear();
  await shift(4);
  await vi.advanceTimersByTimeAsync(SAMPLE_INTERVAL_MS);
  expect(offer).not.toHaveBeenCalled();
});
