// Contracts for the shared reading pointer: it is the sharer's mouse, anchored to the text under
// it or the nearest text so it stays defined over gaps and margins; a selection never replaces its
// position; and a still pointer keeps its name label visible on a chip in the person's colour.
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { useRef } from "react";
import { afterEach, expect, it, vi } from "vitest";

import hostedFixture from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { encodeFrame, FrameKind } from "./frames";
import type { ReadingAnchor } from "./pointer-anchors";
import { AnchorKind, encodePointer, SAMPLE_INTERVAL_MS } from "./pointer-frames";
import { trackPointer } from "./pointer-input";
import { layOutText } from "./pointer-text-harness";
import { handlePresenceList, personColour, presenceRouteFeatureAtom } from "./presence-atoms";
import { PointerOverlay } from "./pointers";

const FEATURE = "alpha";
const PATH = "product/alpha/index.md";
const KEY = `doc:${PATH}`;
const BO = {
  person: "p-bo",
  name: "Bo",
  colour: { hue: 120 },
  location: { kind: "document", path: PATH, editing: false },
  away: false,
  role: "editor",
  slot: 2,
  sharing: true,
  claude: false,
} as const;

afterEach(() => {
  cleanup();
  document.getSelection()?.removeAllRanges();
  Reflect.deleteProperty(document, "caretPositionFromPoint");
  Reflect.deleteProperty(Range.prototype, "getClientRects");
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  localStorage.clear();
});

it("test_pointermove_over_a_selection_sends_the_mouse_position_not_the_selection", () => {
  vi.useFakeTimers();
  render(
    <div data-testid="reading">
      <span data-src="0">Alpha Beta</span>
    </div>,
  );
  const root = screen.getByTestId("reading");
  // Ten pixels a character on 20px lines: "Beta" spans x 70 to 110.
  layOutText(root, { left: 10, top: 10, width: 200, char: 10, line: 20 });
  const text = screen.getByText("Alpha Beta").firstChild!;
  const view: ReadingAnchor = { mode: "document", path: PATH, column: null };
  const range = document.createRange();
  range.setStart(text, 0);
  range.setEnd(text, 5);
  document.getSelection()!.addRange(range);

  const offer = vi.fn();
  const selection = vi.fn();
  const untrack = trackPointer(root, () => view, offer, { selection });
  // The mouse rests over the "e" of "Beta", away from the selection that ends after "Alpha".
  fireEvent.pointerMove(screen.getByText("Alpha Beta"), {
    clientX: 82,
    clientY: 15,
    pointerType: "mouse",
  });
  untrack();
  // The text under the mouse anchors it; where it is beside that character travels apart, in
  // line heights from the character's top left.
  expect(offer).toHaveBeenLastCalledWith({
    kind: AnchorKind.Document,
    key: KEY,
    offset: 7,
    at: { x: 0.1, y: 0.25 },
  });
  expect(selection).toHaveBeenLastCalledWith({
    kind: AnchorKind.Document,
    start: { key: KEY, offset: 0 },
    end: { key: KEY, offset: 5 },
  });
});

it("test_pointer_over_a_gap_between_blocks_stays_anchored_to_the_nearest_text", () => {
  render(
    <div data-testid="reading">
      <p>
        <span data-src="0">First</span>
      </p>
      <div data-testid="gap" />
      <p>
        <span data-src="20">Second</span>
      </p>
    </div>,
  );
  const root = screen.getByTestId("reading");
  // "First" on the line at y 0, "Second" on the line at y 20.
  layOutText(root, { left: 0, top: 0, width: 100, char: 8, line: 20 });
  const view: ReadingAnchor = { mode: "document", path: PATH, column: null };
  const offer = vi.fn();
  const [left, gone] = [vi.fn(), vi.fn()];
  const untrack = trackPointer(root, () => view, offer, { left, gone });
  // Below the text, nearer the second paragraph: no text under the mouse, and still shown.
  fireEvent.pointerMove(screen.getByTestId("gap"), {
    clientX: 52,
    clientY: 50,
    pointerType: "mouse",
  });
  expect(left).not.toHaveBeenCalled();
  // The position in "Second" nearest the mouse anchors it: after its "d", which ends at x 48.
  expect(offer).toHaveBeenLastCalledWith(
    expect.objectContaining({ offset: 26, at: { x: 0.2, y: 1.5 } }),
  );
  fireEvent.pointerLeave(root, { pointerType: "mouse" });
  // Leaving hides the mouse marker only; whatever the reader selected stays shown.
  expect(left).toHaveBeenCalledOnce();
  expect(gone).not.toHaveBeenCalled();
  untrack();
});

function ReadingView() {
  const root = useRef<HTMLDivElement>(null);
  return (
    <div ref={root} data-testid="reading">
      <span data-src="0">Alpha Beta</span>
      <PointerOverlay root={root} mode="document" path={PATH} />
    </div>
  );
}

function receiveBoPointer() {
  const store = createStore();
  const socket = fakePlanSocket();
  store.set(serverInfoAtom, serverInfoSchema.parse(hostedFixture));
  store.set(planSocketAtom, socket.socket);
  store.set(presenceRouteFeatureAtom, FEATURE);
  const frame = { type: "live_presence", feature: FEATURE } as const;
  handlePresenceList(store, { ...frame, event: "presence_list", entries: [BO] });
  handlePresenceList(store, { ...frame, event: "anchors", anchors: [[1, KEY]] });
  render(
    <Provider store={store}>
      <ReadingView />
    </Provider>,
  );
  layOutText(screen.getByTestId("reading"), { left: 10, top: 10, width: 200, char: 10, line: 20 });
  const at = { x: 0.1, y: 0.1 };
  const pointer = encodePointer({ kind: AnchorKind.Document, anchor: 1, offset: 0, at });
  const relayed = Uint8Array.of(BO.slot, 0, ...pointer);
  act(() => socket.receiveBinary(encodeFrame(FrameKind.Pointer, 0, relayed).buffer as ArrayBuffer));
}

/** `value` with each `var(--name)` replaced by the nearest inline definition at or above `from`. */
function resolveVars(value: string, from: HTMLElement): string {
  return value.replace(/var\((--[\w-]+)\)/g, (whole, name: string) => {
    for (let element: HTMLElement | null = from; element; element = element.parentElement) {
      const defined = element.style.getPropertyValue(name).trim();
      if (defined && defined !== whole) return resolveVars(defined, element);
    }
    return whole;
  });
}

it("test_still_pointer_keeps_its_label_on_the_persons_colour", () => {
  vi.useFakeTimers();
  receiveBoPointer();
  act(() => vi.advanceTimersByTime(10_000));

  const layer = document.querySelector<HTMLElement>(".live-pointer-layer");
  expect(layer).not.toBeNull();
  const label = within(layer!).getByText("Bo");
  const chain: HTMLElement[] = [];
  for (let element: HTMLElement | null = label; element && element !== layer;) {
    chain.push(element);
    element = element.parentElement;
  }
  expect(chain.filter((element) => element.hasAttribute("data-faded"))).toEqual([]);
  expect(chain.filter((element) => element.style.opacity === "0")).toEqual([]);
  // The chip fill is set inline, the way the overlay already passes each person's colour.
  const chip = chain.find((element) => element.style.background || element.style.backgroundColor);
  expect(chip, "no element of the label sets a background").toBeDefined();
  const fill = chip!.style.background || chip!.style.backgroundColor;
  expect(resolveVars(fill, chip!)).toBe(personColour(FEATURE, BO.person));
});

it("test_a_moving_mouse_is_measured_once_per_sample_interval_and_once_more_at_rest", () => {
  vi.useFakeTimers();
  render(
    <div data-testid="reading">
      <span data-src="0">Alpha Beta</span>
    </div>,
  );
  const root = screen.getByTestId("reading");
  layOutText(root, { left: 0, top: 0, width: 200, char: 10, line: 20 });
  const caret = vi.spyOn(
    document as Document & { caretPositionFromPoint: () => unknown },
    "caretPositionFromPoint",
  );
  const view: ReadingAnchor = { mode: "document", path: PATH, column: null };
  const offer = vi.fn();
  const untrack = trackPointer(root, () => view, offer);
  const span = screen.getByText("Alpha Beta");
  const move = (x: number) =>
    fireEvent.pointerMove(span, { clientX: x, clientY: 10, pointerType: "mouse" });

  move(10);
  const measured = caret.mock.calls.length;
  expect(offer).toHaveBeenCalledTimes(1);
  for (const x of [20, 30, 40]) move(x);
  expect(caret.mock.calls.length).toBe(measured);
  expect(offer).toHaveBeenCalledTimes(1);

  vi.advanceTimersByTime(SAMPLE_INTERVAL_MS);
  expect(offer).toHaveBeenCalledTimes(2);
  // At rest over the "a" at x 40: beside its left edge, half a line down.
  expect(offer).toHaveBeenLastCalledWith(
    expect.objectContaining({ offset: 4, at: { x: 0, y: 0.5 } }),
  );
  untrack();
});
