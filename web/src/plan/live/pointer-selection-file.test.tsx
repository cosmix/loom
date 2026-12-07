// A rendered document anchors every position to its source, so a selection over several
// paragraphs and list items travels under one anchor. The tint covers the selected text only,
// and the selection outlives the mouse leaving the document.
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { useRef } from "react";
import { afterEach, expect, it, vi } from "vitest";

import hostedFixture from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { planSocketAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { encodeFrame, FrameKind } from "./frames";
import type { ReadingAnchor } from "./pointer-anchors";
import { AnchorKind, encodeSelection } from "./pointer-frames";
import { tintBoxes } from "./pointer-follow-harness";
import { trackPointer } from "./pointer-input";
import { forgetTextLayout, layOutText } from "./pointer-text-harness";
import { handlePresenceList, presenceRouteFeatureAtom } from "./presence-atoms";
import { PointerOverlay } from "./pointers";

const FEATURE = "alpha";
const PATH = "product/alpha/index.md";
const KEY = `doc:${PATH}`;
const VIEW: ReadingAnchor = { mode: "document", path: PATH, column: null };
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
  document.getSelection()?.removeAllRanges();
  cleanup();
  forgetTextLayout();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  localStorage.clear();
});

function Body() {
  return (
    <>
      <p>
        <img alt="" data-testid="image" />
      </p>
      <p>
        <span data-src="0">Alpha Beta</span>
      </p>
      <ul>
        <li>
          <span data-src="12">Gamma</span>
        </li>
      </ul>
    </>
  );
}

function Reading() {
  const root = useRef<HTMLDivElement>(null);
  return (
    <div ref={root} data-testid="reading">
      <Body />
      <PointerOverlay root={root} mode="document" path={PATH} />
    </div>
  );
}

const textOf = (text: string) => screen.getByText(text).firstChild as Text;

/** The reader's own document, tracked: what its selection and mouse send. */
function tracked() {
  render(
    <div data-testid="reading">
      <Body />
    </div>,
  );
  const root = screen.getByTestId("reading");
  layOutText(root, { left: 0, top: 0, width: 400, char: 10, line: 20 });
  const sinks = { selection: vi.fn(), left: vi.fn(), gone: vi.fn() };
  const offer = vi.fn();
  const untrack = trackPointer(root, () => VIEW, offer, sinks);
  const select = (start: [Node, number], end: [Node, number]) => {
    document.getSelection()!.setBaseAndExtent(start[0], start[1], end[0], end[1]);
    fireEvent(document, new Event("selectionchange"));
  };
  return { root, sinks, offer, untrack, select };
}

const span = (start: number, end: number) => ({
  kind: AnchorKind.Document,
  start: { key: KEY, offset: start },
  end: { key: KEY, offset: end },
});

it("test_a_selection_across_a_paragraph_and_a_list_item_is_one_anchored_range", () => {
  const { sinks, untrack, select } = tracked();
  select([textOf("Gamma"), 3], [textOf("Alpha Beta"), 6]);
  expect(sinks.selection).toHaveBeenLastCalledWith(span(6, 15));
  untrack();
});

it("test_a_selection_starting_at_an_image_clamps_to_the_first_text", () => {
  const { sinks, untrack, select } = tracked();
  const image = screen.getByTestId("image");
  select([image.parentElement!, 0], [textOf("Gamma"), 2]);
  expect(sinks.selection).toHaveBeenLastCalledWith(span(0, 14));
  untrack();
});

it("test_the_mouse_leaving_keeps_the_selection_and_collapsing_withdraws_it", () => {
  const { root, sinks, untrack, select } = tracked();
  select([textOf("Alpha Beta"), 6], [textOf("Gamma"), 3]);
  fireEvent.pointerMove(screen.getByText("Gamma"), {
    clientX: 5,
    clientY: 25,
    pointerType: "mouse",
  });
  fireEvent.pointerLeave(root, { pointerType: "mouse" });
  expect(sinks.left).toHaveBeenCalledOnce();
  expect(sinks.gone).not.toHaveBeenCalled();
  expect(sinks.selection).not.toHaveBeenCalledWith(null);
  select([textOf("Gamma"), 1], [textOf("Gamma"), 1]);
  expect(sinks.selection).toHaveBeenLastCalledWith(null);
  untrack();
});

it("test_a_pointer_over_a_view_with_no_text_says_left_and_keeps_the_selection", () => {
  const { root, sinks, untrack } = tracked();
  untrack();
  const concept: ReadingAnchor = { ...VIEW, mode: "concept" };
  const left = vi.fn();
  const gone = vi.fn();
  const stop = trackPointer(root, () => concept, vi.fn(), { left, gone });
  fireEvent.pointerMove(screen.getByText("Gamma"), {
    clientX: 5,
    clientY: 25,
    pointerType: "mouse",
  });
  expect(left).toHaveBeenCalledOnce();
  expect(gone).not.toHaveBeenCalled();
  expect(sinks.selection).not.toHaveBeenCalled();
  stop();
});

it("test_a_hidden_tab_withdraws_everything_and_shows_the_selection_again_when_visible", () => {
  const { sinks, untrack, select } = tracked();
  select([textOf("Alpha Beta"), 6], [textOf("Gamma"), 3]);
  const state = vi.spyOn(document, "visibilityState", "get").mockReturnValue("hidden");
  fireEvent(document, new Event("visibilitychange"));
  expect(sinks.gone).toHaveBeenCalledOnce();
  sinks.selection.mockClear();
  state.mockReturnValue("visible");
  fireEvent(document, new Event("visibilitychange"));
  expect(sinks.selection).toHaveBeenLastCalledWith(span(6, 15));
  untrack();
});

it("test_a_received_range_over_two_blocks_tints_only_their_selected_text", () => {
  vi.stubGlobal(
    "matchMedia",
    vi.fn(() => ({ matches: false, addEventListener: vi.fn(), removeEventListener: vi.fn() })),
  );
  const store = createStore();
  const socket = fakePlanSocket();
  const info = serverInfoSchema.parse(hostedFixture);
  store.set(serverInfoAtom, info);
  store.set(youAtom, info.you);
  store.set(planSocketAtom, socket.socket);
  store.set(presenceRouteFeatureAtom, FEATURE);
  const frame = { type: "live_presence", feature: FEATURE } as const;
  handlePresenceList(store, { ...frame, event: "presence_list", entries: [BO] });
  handlePresenceList(store, { ...frame, event: "anchors", anchors: [[1, KEY]] });
  render(
    <Provider store={store}>
      <Reading />
    </Provider>,
  );
  const text = layOutText(screen.getByTestId("reading"), {
    left: 0,
    top: 0,
    width: 400,
    char: 10,
    line: 20,
  });
  const range = { anchor: 1 };
  const body = encodeSelection({
    kind: AnchorKind.Document,
    start: { ...range, offset: 6 },
    end: { ...range, offset: 15 },
  });
  const bytes = encodeFrame(FrameKind.Pointer, 0, Uint8Array.of(BO.slot, 0, ...body));
  socket.receiveBinary(bytes.buffer as ArrayBuffer);
  expect(tintBoxes()).toEqual(
    text.boxesOf([
      ["Alpha Beta", 6, 10],
      ["Gamma", 0, 3],
    ]),
  );
});
