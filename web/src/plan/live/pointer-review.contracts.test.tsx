// Contracts for the shared reading pointer (D7): a selection never replaces the pointer's
// position, and a still pointer keeps its name label visible on a chip in the person's colour.
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { useRef } from "react";
import { afterEach, expect, it, vi } from "vitest";

import hostedFixture from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { encodeFrame, FrameKind } from "./frames";
import { sampleAt, type ReadingAnchor } from "./pointer-anchors";
import { AnchorKind, encodePointer } from "./pointer-frames";
import { trackPointer } from "./pointer-input";
import { handlePresenceList, presenceRouteFeatureAtom } from "./presence-atoms";
import { PointerOverlay } from "./pointers";

const FEATURE = "alpha";
const PATH = "product/alpha/index.md";
const KEY = `doc:${PATH}`;
const BO = {
  person: "p-bo",
  name: "Bo",
  colour: { index: 4 },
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

it("test_pointermove_over_a_selection_sends_the_caret_under_the_pointer", () => {
  vi.useFakeTimers();
  render(
    <div data-testid="reading">
      <span data-src="0">Alpha Beta</span>
    </div>,
  );
  const root = screen.getByTestId("reading");
  const text = screen.getByText("Alpha Beta").firstChild!;
  const view: ReadingAnchor = { mode: "document", path: PATH, column: null };
  const range = document.createRange();
  range.setStart(text, 0);
  range.setEnd(text, 5);
  document.getSelection()!.addRange(range);
  // The pointer rests over "Beta", away from the selection that ends after "Alpha".
  Object.defineProperty(document, "caretPositionFromPoint", {
    configurable: true,
    value: () => ({ offsetNode: text, offset: 8 }),
  });
  const caret = sampleAt(root, view, { node: text, offset: 8 })!;
  const focus = sampleAt(root, view, { node: text, offset: 5 })!;
  expect(caret.offset).not.toBe(focus.offset);

  const offer = vi.fn();
  const untrack = trackPointer(root, () => view, offer);
  fireEvent.pointerMove(root, { clientX: 80, clientY: 20, pointerType: "mouse" });
  untrack();
  expect(offer).toHaveBeenCalled();
  expect(offer.mock.lastCall?.[0]).toMatchObject({ key: caret.key, offset: caret.offset });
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
  vi.spyOn(screen.getByTestId("reading"), "getBoundingClientRect").mockReturnValue(
    new DOMRect(10, 10, 200, 200),
  );
  Object.defineProperty(Range.prototype, "getClientRects", {
    configurable: true,
    value: () => [new DOMRect(30, 30, 0, 20)],
  });
  const pointer = encodePointer({ kind: AnchorKind.Document, anchor: 1, offset: 1 });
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
  expect(resolveVars(fill, chip!)).toContain(`var(--live-colour-${BO.colour.index})`);
});
