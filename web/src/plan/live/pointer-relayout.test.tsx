// A still mouse over a document whose layout changes (a summary opening or folding) is
// re-measured: the fractions sent before refer to boxes that are gone.
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import type { ReadingAnchor } from "./pointer-anchors";
import { SAMPLE_INTERVAL_MS } from "./pointer-frames";
import { trackPointer } from "./pointer-input";

const view: ReadingAnchor = { mode: "document", path: "product/alpha/index.md", column: null };

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

/** A reading root whose box is `height` tall; `grow` changes it and touches the DOM like a render. */
function reading() {
  render(
    <div data-testid="reading">
      <span data-src="0">Alpha Beta</span>
    </div>,
  );
  const root = screen.getByTestId("reading");
  let height = 100;
  vi.spyOn(root, "getBoundingClientRect").mockImplementation(() => new DOMRect(0, 0, 200, height));
  const grow = async (next: number) => {
    height = next;
    root.append(document.createElement("i"));
    // The observers report on a microtask and a frame.
    await vi.advanceTimersByTimeAsync(20);
  };
  return { root, grow, span: screen.getByText("Alpha Beta") };
}

const move = (span: HTMLElement) =>
  fireEvent.pointerMove(span, { clientX: 50, clientY: 20, pointerType: "mouse" });

it("test_a_layout_change_under_a_still_mouse_offers_a_sample_against_the_new_layout", async () => {
  const { root, grow, span } = reading();
  const offer = vi.fn();
  const untrack = trackPointer(root, () => view, offer);
  move(span);
  expect(offer).toHaveBeenLastCalledWith(expect.objectContaining({ at: { x: 0.25, y: 0.2 } }));
  offer.mockClear();

  await vi.advanceTimersByTimeAsync(SAMPLE_INTERVAL_MS);
  await grow(200);
  expect(offer).toHaveBeenCalledOnce();
  expect(offer).toHaveBeenLastCalledWith(expect.objectContaining({ at: { x: 0.25, y: 0.1 } }));
  untrack();
});

it("test_layout_changes_inside_one_interval_end_in_one_sample_of_the_last_layout", async () => {
  const { root, grow, span } = reading();
  const offer = vi.fn();
  const untrack = trackPointer(root, () => view, offer);
  move(span);
  offer.mockClear();

  await grow(200);
  await grow(400);
  expect(offer).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(SAMPLE_INTERVAL_MS);
  expect(offer).toHaveBeenCalledOnce();
  expect(offer).toHaveBeenLastCalledWith(expect.objectContaining({ at: { x: 0.25, y: 0.05 } }));
  untrack();
});

it("test_a_layout_change_with_no_mouse_over_the_document_offers_nothing", async () => {
  const { root, grow, span } = reading();
  const offer = vi.fn();
  const untrack = trackPointer(root, () => view, offer);
  await grow(200);
  await vi.advanceTimersByTimeAsync(SAMPLE_INTERVAL_MS);
  expect(offer).not.toHaveBeenCalled();

  move(span);
  offer.mockClear();
  fireEvent.pointerLeave(root, { pointerType: "mouse" });
  await vi.advanceTimersByTimeAsync(SAMPLE_INTERVAL_MS);
  await grow(300);
  await vi.advanceTimersByTimeAsync(SAMPLE_INTERVAL_MS);
  expect(offer).not.toHaveBeenCalled();
  untrack();
});

it("test_untracking_stops_the_layout_watch", async () => {
  const { root, grow, span } = reading();
  const offer = vi.fn();
  const untrack = trackPointer(root, () => view, offer);
  move(span);
  untrack();
  offer.mockClear();
  await grow(200);
  await vi.advanceTimersByTimeAsync(SAMPLE_INTERVAL_MS);
  expect(offer).not.toHaveBeenCalled();
});
