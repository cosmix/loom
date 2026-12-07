import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { useRef } from "react";
import { afterEach, expect, it, vi } from "vitest";
import * as encoding from "lib0/encoding";
import { Awareness, encodeAwarenessUpdate } from "y-protocols/awareness";
import * as sync from "y-protocols/sync";
import * as Y from "yjs";

import docFixture from "@/plan/api/fixtures/files-doc.json";
import hostedFixture from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { docViewSchema } from "@/plan/api/schema-files";
import { planSocketAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { decodeFrame, encodeFrame, FrameKind } from "./frames";
import { AnchorKind, encodePointer } from "./pointer-frames";
import {
  handlePresenceList,
  presenceRouteFeatureAtom,
  showOthersPointersAtom,
} from "./presence-atoms";
import { PointerOverlay } from "./pointers";

const FEATURE = "alpha";
const PATH = "product/alpha/index.md";
const KEY = `doc:${PATH}`;
const LIVE_TEXT = "# Alpha Beta";
const DOC = docViewSchema.parse({
  ...docFixture,
  path: `doc/${PATH}`,
  feature: FEATURE,
  misplaced: false,
  text: LIVE_TEXT,
});
const ENTRY = {
  person: "p-bo",
  name: "Bo Lee",
  colour: { hue: 120 },
  location: { kind: "document", path: PATH, editing: false },
  away: false,
  role: "editor",
  slot: 2,
  sharing: true,
  claude: false,
} as const;

// The signed-in person of the hosted fixture: the server has the tab once this entry is listed.
const ME = { ...ENTRY, person: "ada", name: "Ada", colour: { hue: 30 }, slot: 1 } as const;

function ReadingView({ live }: { live: boolean }) {
  const root = useRef<HTMLDivElement>(null);
  return (
    <div ref={root} data-testid="reading">
      <span data-src={live ? 2 : 0}>Alpha Beta</span>
      <PointerOverlay root={root} mode="document" path={PATH} document={live ? DOC : undefined} />
    </div>
  );
}

function setup({ hosted = true, reducedMotion = false, live = false } = {}) {
  vi.useFakeTimers();
  vi.stubGlobal(
    "matchMedia",
    vi.fn(() => ({
      matches: reducedMotion,
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
    })),
  );
  const store = createStore();
  const socket = fakePlanSocket();
  const roster = (
    entries: (typeof ENTRY | (Omit<typeof ENTRY, "sharing"> & { sharing: false }))[],
  ) =>
    handlePresenceList(store, {
      type: "live_presence",
      event: "presence_list",
      feature: FEATURE,
      entries: [ME, ...entries],
    });
  const anchor = (id: number) =>
    handlePresenceList(store, {
      type: "live_presence",
      event: "anchors",
      feature: FEATURE,
      anchors: [[id, KEY]],
    });
  const info = serverInfoSchema.parse({
    ...hostedFixture,
    hosted: hosted ? hostedFixture.hosted : undefined,
  });
  store.set(serverInfoAtom, info);
  store.set(youAtom, info.you);
  store.set(planSocketAtom, socket.socket);
  store.set(presenceRouteFeatureAtom, FEATURE);
  roster([ENTRY]);
  anchor(1);
  render(
    <Provider store={store}>
      <ReadingView live={live} />
    </Provider>,
  );
  vi.spyOn(screen.getByTestId("reading"), "getBoundingClientRect").mockReturnValue(
    new DOMRect(10, 10, 200, 200),
  );
  const rects = vi.fn(() => [new DOMRect(30, 30, 0, 20)]);
  Object.defineProperty(Range.prototype, "getClientRects", { configurable: true, value: rects });
  /**
   * The mouse at fractions `x`, `y` of the reading box, mocked at 10,10 200x200, sent as line
   * heights from the anchored character, whose rect is mocked at 30,30 and 20px tall.
   */
  const relay = (x: number, y: number, id = 1) => {
    // The text starts at its run's source offset: 2 in the live view.
    const offset = live ? 2 : 0;
    const at = { x: (10 + 200 * x - 30) / 20, y: (10 + 200 * y - 30) / 20 };
    const bytes = encodePointer({ kind: AnchorKind.Document, anchor: id, offset, at });
    socket.receiveBinary(
      encodeFrame(FrameKind.Pointer, 0, Uint8Array.of(2, 0, ...bytes)).buffer as ArrayBuffer,
    );
  };
  return { store, relay, roster, rects, socket };
}

const layer = () => document.querySelector(".live-pointer-layer");
const marker = () => document.querySelector<HTMLElement>(".live-pointer-marker");
const name = () => layer()?.querySelector(".live-pointer-name");

/** The name chip is rendered, not hidden, and names someone for as long as the pointer shows. */
function expectLabelShown() {
  const label = name();
  expect(label).toBeInstanceOf(HTMLElement);
  expect(label?.closest("[hidden]")).toBeNull();
  for (let element = label; element instanceof HTMLElement; element = element.parentElement) {
    const { display, visibility, opacity } = element.style;
    expect(display).not.toBe("none");
    expect(visibility).not.toBe("hidden");
    expect(opacity).not.toBe("0");
  }
  expect(label?.textContent?.trim()).not.toBe("");
}

afterEach(() => {
  cleanup();
  Reflect.deleteProperty(Range.prototype, "getClientRects");
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  localStorage.clear();
});

it("test_pointer_label_stays_and_the_pointer_expires_after_stillness", () => {
  const { relay } = setup();
  relay(0.1, 0.1);
  act(() => vi.advanceTimersByTime(29_999));
  expectLabelShown();
  expect(name()?.textContent).toBe("Bo Lee");
  relay(0.2, 0.1);
  act(() => vi.advanceTimersByTime(29_999));
  expect(marker()).not.toBeNull();
  act(() => vi.advanceTimersByTime(1));
  expect(marker()).toBeNull();
});

it("test_edge_marker_points_toward_an_offscreen_pointer_and_scrolls_on_click", () => {
  const { relay } = setup();
  // Below the visible part of the reading box.
  relay(0.2, 1.5);
  expect(marker()?.dataset.direction).toBe("down");
  const edge = marker()!.querySelector("button")!;
  expect(edge.textContent).toBe("Bo Lee");
  // The edge scrolls to the text the pointer names.
  const text = screen.getByText("Alpha Beta");
  text.scrollIntoView = vi.fn();
  fireEvent.click(edge);
  expect(text.scrollIntoView).toHaveBeenCalledOnce();
});

it("test_pointer_visibility_toggle_hides_the_overlay", () => {
  const { relay, store } = setup();
  relay(0.1, 0.1);
  expect(layer()?.getAttribute("aria-hidden")).toBe("true");
  act(() => store.set(showOthersPointersAtom, false));
  expect(layer()).toBeNull();
  act(() => store.set(showOthersPointersAtom, true));
  expect(marker()).not.toBeNull();
});

it("test_reduced_motion_jumps_to_each_new_position", () => {
  const { relay } = setup({ reducedMotion: true });
  relay(0.1, 0.15);
  expect(marker()?.style.transform).toBe("translate(30px, 40px)");
  relay(0.25, 0.35);
  expect(marker()?.style.transform).toBe("translate(60px, 80px)");
});

it("test_solo_mode_renders_no_overlay_and_sends_nothing", () => {
  const { relay, socket } = setup({ hosted: false, live: true });
  relay(0.1, 0.1);
  fireEvent.pointerMove(screen.getByTestId("reading"));
  expect(layer()).toBeNull();
  expect(socket.send).not.toHaveBeenCalled();
  expect(socket.sendBinary).not.toHaveBeenCalled();
});

async function receiveLiveCursor(socket: ReturnType<typeof fakePlanSocket>, server: Y.Doc) {
  const awareness = new Awareness(server);
  const text = server.getText("text");
  text.insert(0, LIVE_TEXT);
  const pos = Y.createRelativePositionFromTypeIndex(text, LIVE_TEXT.indexOf("Beta"));
  awareness.setLocalState({
    user: { id: ENTRY.person, name: ENTRY.name, color: "red", colorLight: "pink" },
    cursor: { anchor: pos, head: pos },
  });
  await act(async () => {
    socket.receive({
      type: "live",
      event: "opened",
      path: PATH,
      channel: 4,
      incarnation: "test",
      editable: true,
    });
    const step2 = encoding.createEncoder();
    sync.writeSyncStep2(step2, server);
    socket.receiveBinary(
      encodeFrame(FrameKind.Sync, 4, encoding.toUint8Array(step2)).slice().buffer,
    );
    const update = encodeAwarenessUpdate(awareness, [server.clientID]);
    socket.receiveBinary(encodeFrame(FrameKind.DocAwareness, 4, update).slice().buffer);
  });
}

it("test_rendered_cursor_resolves_the_live_source_offset_and_yields_to_a_reading_pointer", async () => {
  const { socket, relay } = setup({ live: true });
  const server = new Y.Doc();
  const setStart = vi.spyOn(Range.prototype, "setStart");
  try {
    await receiveLiveCursor(socket, server);
    const node = screen.getByText("Alpha Beta").firstChild;
    expect(setStart).toHaveBeenCalledWith(node, 6);
    expect(marker()).not.toBeNull();
    // A reading pointer of the same person takes the one marker, at its mouse position.
    relay(0.25, 0.35);
    expect(document.querySelectorAll(".live-pointer-marker")).toHaveLength(1);
    act(() => vi.advanceTimersByTime(1000));
    expect(marker()?.style.transform).toBe("translate(60px, 80px)");
    cleanup();
    expect(socket.send).toHaveBeenCalledWith({ type: "live", command: "close", channel: 4 });
  } finally {
    server.destroy();
  }
});

it("test_rendered_cursor_keeps_its_label_and_expires_without_another_awareness_update", async () => {
  const { socket } = setup({ live: true });
  const server = new Y.Doc();
  try {
    // Keep the cursor expiry between the awareness protocol's own expiry checks.
    act(() => vi.advanceTimersByTime(100));
    await receiveLiveCursor(socket, server);
    act(() => vi.advanceTimersByTime(29_999));
    expectLabelShown();
    expect(marker()).not.toBeNull();
    act(() => vi.advanceTimersByTime(1));
    expect(marker()).toBeNull();
  } finally {
    server.destroy();
  }
});

it("test_unknown_anchors_are_ignored_and_private_pointers_are_removed", () => {
  const { relay, roster } = setup();
  relay(0.1, 0.1, 2);
  expect(marker()).toBeNull();
  relay(0.1, 0.1);
  expect(marker()).not.toBeNull();
  act(() => roster([{ ...ENTRY, sharing: false }]));
  expect(marker()).toBeNull();
  act(() => roster([ENTRY]));
  expect(marker()).toBeNull();
});

it("test_reading_selection_sends_both_utf16_endpoints_as_its_own_range", () => {
  const { socket } = setup();
  const selection = document.getSelection()!;
  const text = screen.getByText("Alpha Beta").firstChild!;
  const range = document.createRange();
  range.setStart(text, 1);
  range.setEnd(text, 5);
  selection.removeAllRanges();
  selection.addRange(range);
  fireEvent(document, new Event("selectionchange"));

  expect(socket.send).toHaveBeenLastCalledWith({
    type: "live_presence",
    command: "anchor",
    id: 1,
    key: KEY,
  });
  const result = decodeFrame(socket.sendBinary.mock.calls.at(-1)![0]);
  expect(result?.kind).toBe(FrameKind.Pointer);
  // A range in its own frame: the pointer is not replaced by the selection's end.
  expect(result && [...result.payload]).toEqual([0x10, 1, 0, 1, 1, 0, 5]);
  selection.removeAllRanges();
});
