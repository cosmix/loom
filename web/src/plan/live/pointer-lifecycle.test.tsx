import { act, cleanup, render, screen } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { useRef } from "react";
import { afterEach, expect, it, vi } from "vitest";

import hostedFixture from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { planSocketAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { encodeFrame, FrameKind } from "./frames";
import {
  AnchorKind,
  encodeGone,
  encodePointer,
  encodeSelection,
  SAMPLE_INTERVAL_MS,
} from "./pointer-frames";
import { pointerRegistry, onPage } from "./pointer-receive";
import { handlePresenceList, presenceRouteFeatureAtom } from "./presence-atoms";
import { PointerOverlay } from "./pointers";

const FEATURE = "alpha";
const PATH = "product/alpha/index.md";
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
const ME = { ...BO, person: "ada", name: "Ada", colour: { index: 1 }, slot: 1 } as const;

afterEach(() => {
  cleanup();
  Reflect.deleteProperty(Range.prototype, "getClientRects");
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  localStorage.clear();
});

function Reading({ path = PATH }: { path?: string }) {
  const root = useRef<HTMLDivElement>(null);
  return (
    <div ref={root} data-testid="reading">
      <span data-src="0">Alpha Beta</span>
      <PointerOverlay root={root} mode="document" path={path} />
    </div>
  );
}

function setup(caretAt = { x: 30, y: 30 }) {
  vi.useFakeTimers();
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
  handlePresenceList(store, { ...frame, event: "presence_list", entries: [ME, BO] });
  handlePresenceList(store, { ...frame, event: "anchors", anchors: [[1, `doc:${PATH}`]] });
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue(
    new DOMRect(10, 10, 200, 200),
  );
  const at = { ...caretAt };
  Object.defineProperty(Range.prototype, "getClientRects", {
    configurable: true,
    value: () => [new DOMRect(at.x, at.y, 40, 20)],
  });
  const receive = (payload: Uint8Array) =>
    socket.receiveBinary(
      encodeFrame(FrameKind.Pointer, 0, Uint8Array.of(BO.slot, 0, ...payload))
        .buffer as ArrayBuffer,
    );
  const mount = () =>
    render(
      <Provider store={store}>
        <Reading />
      </Provider>,
    );
  return { store, socket, receive, mount, at };
}

const caret = (offset: number) => encodePointer({ kind: AnchorKind.Document, anchor: 1, offset });
const marker = () => document.querySelector<HTMLElement>(".live-pointer-marker");
const at = (element: HTMLElement | null) => {
  const [x, y] = /translate\(([-\d.]+)px, ([-\d.]+)px\)/
    .exec(element?.style.transform ?? "")!
    .slice(1);
  return { x: Number(x), y: Number(y) };
};

it("test_a_pointer_that_arrived_before_the_overlay_mounted_is_shown_on_mount", () => {
  const { store, socket, receive, mount } = setup();
  // The registry exists as soon as the socket does; the reading surface mounts later.
  pointerRegistry(store, socket.socket);
  receive(caret(1));
  expect(marker()).toBeNull();
  mount();
  expect(marker()).not.toBeNull();
  expect(screen.getByText("Bo")).toBeTruthy();
});

it("test_a_pointer_survives_the_overlay_remounting", () => {
  const { receive, mount } = setup();
  const first = mount();
  receive(caret(1));
  expect(marker()).not.toBeNull();
  first.unmount();
  mount();
  expect(marker()).not.toBeNull();
});

it("test_gone_hides_the_pointer_and_its_selection_at_once", () => {
  const { receive, mount } = setup();
  mount();
  receive(caret(1));
  receive(encodeSelection({ kind: AnchorKind.Document, anchor: 1, start: 0, end: 5 }));
  expect(marker()).not.toBeNull();
  expect(document.querySelectorAll(".live-pointer-selection").length).toBeGreaterThan(0);
  receive(encodeGone());
  expect(marker()).toBeNull();
  expect(document.querySelectorAll(".live-pointer-selection")).toHaveLength(0);
});

it("test_a_selection_is_drawn_apart_from_the_caret_and_an_empty_range_clears_it", () => {
  const { receive, mount, at: where } = setup();
  mount();
  receive(caret(8));
  receive(encodeSelection({ kind: AnchorKind.Document, anchor: 1, start: 0, end: 5 }));
  expect(at(marker())).toEqual({ x: 20, y: 30 });
  expect(document.querySelectorAll(".live-pointer-selection").length).toBeGreaterThan(0);
  where.x = 90;
  receive(encodeSelection({ kind: AnchorKind.Document, anchor: 1, start: 3, end: 3 }));
  expect(document.querySelectorAll(".live-pointer-selection")).toHaveLength(0);
  expect(marker()).not.toBeNull();
});

it("test_a_selection_alone_still_shows_the_sharer_at_its_moving_end", () => {
  const { receive, mount } = setup();
  mount();
  receive(encodeSelection({ kind: AnchorKind.Document, anchor: 1, start: 0, end: 5 }));
  expect(marker()).not.toBeNull();
});

it("test_the_pointer_glides_at_constant_speed_over_one_sample_interval", () => {
  const { receive, mount, at: where } = setup();
  mount();
  receive(caret(1));
  const start = at(marker()).x;
  where.x = 130;
  receive(caret(2));
  // Frames land every 16 ms: three of them cover 48 of the 50 ms, each a third of the way
  // further than the last. An ease-out would shrink every step.
  const xs = [start];
  for (let frame = 0; frame < 3; frame++) {
    act(() => vi.advanceTimersByTime(16));
    xs.push(at(marker()).x);
  }
  const steps = xs.slice(1).map((x, i) => x - xs[i]);
  steps.forEach((step) => expect(step).toBeCloseTo(32, 0));
  act(() => vi.advanceTimersByTime(SAMPLE_INTERVAL_MS));
  expect(at(marker()).x).toBe(start + 100);
});

it("test_a_sample_arriving_mid_glide_continues_from_the_displayed_position", () => {
  const { receive, mount, at: where } = setup();
  mount();
  receive(caret(1));
  const start = at(marker()).x;
  where.x = 130;
  receive(caret(2));
  act(() => vi.advanceTimersByTime(20));
  const mid = at(marker()).x;
  expect(mid).toBeGreaterThan(start);
  expect(mid).toBeLessThan(start + 100);
  where.x = 30;
  receive(caret(3));
  // Heading back: the first frame moves from `mid`, it does not jump to either end first.
  act(() => vi.advanceTimersByTime(16));
  const next = at(marker()).x;
  expect(next).toBeLessThan(mid);
  expect(next).toBeGreaterThan(start);
});

it("test_the_name_chip_uses_the_person_colour_and_its_ink", () => {
  const { receive, mount } = setup();
  mount();
  receive(caret(1));
  const chip = screen.getByText("Bo").closest<HTMLElement>(".live-pointer-name")!;
  expect(chip.style.background).toBe("var(--pointer-colour)");
  expect(chip.style.color).toBe("var(--pointer-ink)");
  const wrapper = chip.closest(".live-pointer-marker")!.parentElement!;
  expect(wrapper.style.getPropertyValue("--pointer-colour")).toBe("var(--live-colour-4)");
  expect(wrapper.style.getPropertyValue("--pointer-ink")).toBe("var(--live-colour-ink-4)");
});

it("test_a_follow_navigation_within_one_feature_keeps_the_overlay_mounted", () => {
  const { store, mount } = setup();
  const add = vi.spyOn(HTMLElement.prototype, "addEventListener");
  const view = mount();
  const listeners = () => add.mock.calls.filter(([type]) => type === "pointermove").length;
  const before = listeners();
  expect(before).toBeGreaterThan(0);
  // Following someone to another document of the same feature changes only the path.
  view.rerender(
    <Provider store={store}>
      <Reading path="product/alpha/vision.md" />
    </Provider>,
  );
  expect(listeners()).toBe(before);
});

it("test_a_chat_panel_open_beside_the_document_does_not_hide_its_pointers", () => {
  const view = { mode: "document", path: PATH, column: null } as const;
  const beside = { ...BO, location: { ...BO.location, chat: { id: "c1", name: "Review" } } };
  expect(onPage(beside, view, "ada")).toBe(true);
  expect(onPage({ ...beside, location: { kind: "chat", id: "c1", name: "Review" } }, view)).toBe(
    false,
  );
});
