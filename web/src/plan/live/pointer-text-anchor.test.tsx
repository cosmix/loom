// A shared pointer names the text under the sharer's mouse. Two people see the same document at
// different widths, zooms and scroll positions, so the receiver must draw the marker over the
// same word, not at the same place in a paragraph that wraps differently on its screen.
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { useRef } from "react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import hostedFixture from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { encodeFrame, FrameKind } from "./frames";
import { targetFor, type ReadingAnchor } from "./pointer-anchors";
import { mouseSampleAt } from "./pointer-box";
import { AnchorKind, encodePointer, SAMPLE_INTERVAL_MS, type MouseSample } from "./pointer-frames";
import { trackPointer } from "./pointer-input";
import { layoutPointer, visibleBounds } from "./pointer-layout";
import { forgetTextLayout, layOutText } from "./pointer-text-harness";
import { handlePresenceList, presenceRouteFeatureAtom } from "./presence-atoms";
import { PointerOverlay } from "./pointers";

const PATH = "product/alpha/index.md";
const VIEW: ReadingAnchor = { mode: "document", path: PATH, column: null };
const LEAD = "The expedition logged every landmark on the way from the far ridge to the river. ";
const TEXT = `${LEAD.repeat(2)}The cartographer drew the final route.`;
const NARROW = { left: 20, top: 40, width: 300, char: 8, line: 20 };
const WIDE = { left: 200, top: 90, width: 760, char: 8, line: 20 };

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  cleanup();
  forgetTextLayout();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

function reading() {
  render(
    <div data-testid="reading">
      <p>
        <span data-src="0">{TEXT}</span>
      </p>
    </div>,
  );
  return screen.getByTestId("reading");
}

/** Where the receiver draws `sample` in the document as it is laid out now. */
function drawn(root: HTMLElement, sample: MouseSample) {
  const target = targetFor(root, VIEW, sample)!;
  const layout = layoutPointer(root, visibleBounds(root), target, sample.at)!;
  return { x: layout.x, y: layout.y };
}

/** A point a quarter into a character and a little below its top. */
const over = (rect: DOMRect) => ({ x: rect.left + rect.width / 4, y: rect.top + 7 });

it("test_a_pointer_over_a_word_lands_on_that_word_when_the_receiver_wraps_differently", () => {
  const root = reading();
  const text = layOutText(root, NARROW);
  const mouse = over(text.rectOf("cartographer"));
  const sample = mouseSampleAt(root, VIEW, mouse.x, mouse.y, root)!;

  text.relayout(WIDE);
  expect(text.rectOf("cartographer").left - WIDE.left).not.toBe(
    text.rectOf("cartographer").left - NARROW.left,
  );
  expect(drawn(root, sample)).toEqual(over(text.rectOf("cartographer")));
});

it("test_a_pointer_keeps_its_word_and_its_place_beside_it_at_another_zoom", () => {
  const root = reading();
  const text = layOutText(root, NARROW);
  const word = text.rectOf("cartographer");
  // A tenth of a line into the word's first letter and a quarter of a line down.
  const sample = mouseSampleAt(root, VIEW, word.left + 2, word.top + 5, root)!;

  text.relayout({ ...WIDE, char: 12, line: 30 });
  const zoomed = text.rectOf("cartographer");
  const at = drawn(root, sample);
  expect(at.x).toBeCloseTo(zoomed.left + 3, 1);
  expect(at.y).toBeCloseTo(zoomed.top + 7.5, 1);
});

it("test_a_scroll_under_a_still_mouse_sends_the_word_now_under_it", async () => {
  const root = reading();
  const text = layOutText(root, NARROW);
  const offer = vi.fn();
  const untrack = trackPointer(root, () => VIEW, offer);
  const mouse = over(text.rectOf("cartographer"));
  fireEvent.pointerMove(root, { clientX: mouse.x, clientY: mouse.y, pointerType: "mouse" });
  await vi.advanceTimersByTimeAsync(SAMPLE_INTERVAL_MS);
  const before = offer.mock.lastCall![0] as MouseSample;

  // The document scrolls back two lines; the mouse stays where it is on screen.
  text.relayout({ top: NARROW.top + 2 * NARROW.line });
  fireEvent.scroll(document);
  await vi.advanceTimersByTimeAsync(SAMPLE_INTERVAL_MS);
  const sample = offer.mock.lastCall![0] as MouseSample;
  const under = mouseSampleAt(root, VIEW, mouse.x, mouse.y, root)!;
  expect(sample.offset).toBe(under.offset);
  expect(sample.offset).not.toBe(before.offset);

  // The receiver, wider and scrolled elsewhere, draws it over the same character.
  text.relayout(WIDE);
  const target = targetFor(root, VIEW, sample);
  expect(target && "point" in target ? target.point.offset : -1).toBe(under.offset);
  const expected = text.rectAt(under.offset);
  expect(drawn(root, sample).x).toBeGreaterThanOrEqual(expected.left - expected.width);
  expect(drawn(root, sample).x).toBeLessThan(expected.right);
  expect(drawn(root, sample).y).toBeGreaterThanOrEqual(expected.top);
  expect(drawn(root, sample).y).toBeLessThan(expected.bottom);
  untrack();
});

function ReadingView() {
  const root = useRef<HTMLDivElement>(null);
  return (
    <div ref={root} data-testid="reading">
      <p>
        <span data-src="0">{TEXT}</span>
      </p>
      <PointerOverlay root={root} mode="document" path={PATH} />
    </div>
  );
}

function overlay() {
  const store = createStore();
  const socket = fakePlanSocket();
  store.set(serverInfoAtom, serverInfoSchema.parse(hostedFixture));
  store.set(planSocketAtom, socket.socket);
  store.set(presenceRouteFeatureAtom, "alpha");
  const frame = { type: "live_presence", feature: "alpha" } as const;
  const bo = {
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
  const me = { ...bo, person: "ada", name: "Ada", slot: 1 } as const;
  handlePresenceList(store, { ...frame, event: "presence_list", entries: [bo, me] });
  handlePresenceList(store, { ...frame, event: "anchors", anchors: [[1, `doc:${PATH}`]] });
  render(
    <Provider store={store}>
      <ReadingView />
    </Provider>,
  );
  const relay = (offset: number) => {
    const bytes = encodePointer({
      kind: AnchorKind.Document,
      anchor: 1,
      offset,
      at: { x: 0, y: 0 },
    });
    act(() =>
      socket.receiveBinary(
        encodeFrame(FrameKind.Pointer, 0, Uint8Array.of(2, 0, ...bytes)).buffer as ArrayBuffer,
      ),
    );
  };
  return { socket, relay };
}

it("test_drawing_someone_elses_pointer_does_not_re_measure_a_still_mouse", async () => {
  const { socket, relay } = overlay();
  const root = screen.getByTestId("reading");
  const text = layOutText(root, NARROW);
  const caret = vi.spyOn(
    document as Document & { caretPositionFromPoint: () => unknown },
    "caretPositionFromPoint",
  );
  const mouse = over(text.rectOf("cartographer"));
  fireEvent.pointerMove(root, { clientX: mouse.x, clientY: mouse.y, pointerType: "mouse" });
  await vi.advanceTimersByTimeAsync(SAMPLE_INTERVAL_MS);
  const measured = caret.mock.calls.length;
  const sent = socket.sendBinary.mock.calls.length;

  // Bo's pointer moves across the text for a second while this person's mouse rests.
  for (let step = 0; step < 8; step++) {
    relay(step * 10);
    await vi.advanceTimersByTimeAsync(SAMPLE_INTERVAL_MS);
  }
  expect(document.querySelector(".live-pointer-marker")).not.toBeNull();
  expect(caret.mock.calls.length).toBe(measured);
  expect(socket.sendBinary.mock.calls.length).toBe(sent);
});
