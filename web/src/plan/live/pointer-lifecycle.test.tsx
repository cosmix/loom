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
  encodeLeft,
  encodePointer,
  encodeSelection,
  SAMPLE_INTERVAL_MS,
} from "./pointer-frames";
import { PLAYBACK_DELAY_MS } from "./pointer-motion";
import { pointerRegistry, onPage } from "./pointer-receive";
import {
  handlePresenceList,
  personColour,
  personInk,
  presenceRouteFeatureAtom,
} from "./presence-atoms";
import { PointerOverlay } from "./pointers";

const FEATURE = "alpha";
const PATH = "product/alpha/index.md";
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
const ME = { ...BO, person: "ada", name: "Ada", colour: { hue: 30 }, slot: 1 } as const;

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

/**
 * The mouse at `x`, `y` of the reading box, which starts 10px in: measured from the anchored
 * character's top left at 30,30, in its 20px line height.
 */
const mouse = (x: number, y: number) =>
  encodePointer({
    kind: AnchorKind.Document,
    anchor: 1,
    offset: 0,
    at: { x: (x - 20) / 20, y: (y - 20) / 20 },
  });
/** Bo's selection of `start` to `end` in the document; equal ends clear it. */
const range = (start: number, end: number) =>
  encodeSelection({
    kind: AnchorKind.Document,
    start: { anchor: 1, offset: start },
    end: { anchor: 1, offset: end },
  });
const marker = () => document.querySelector<HTMLElement>(".live-pointer-marker");
const tints = () => document.querySelectorAll(".live-pointer-selection");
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
  receive(mouse(20, 30));
  expect(marker()).toBeNull();
  mount();
  expect(marker()).not.toBeNull();
  expect(screen.getByText("Bo")).toBeTruthy();
});

it("test_a_pointer_survives_the_overlay_remounting", () => {
  const { receive, mount } = setup();
  const first = mount();
  receive(mouse(20, 30));
  expect(marker()).not.toBeNull();
  first.unmount();
  mount();
  expect(marker()).not.toBeNull();
});

it("test_the_mouse_leaving_hides_the_marker_and_keeps_the_selection_shown", () => {
  const { receive, mount } = setup();
  mount();
  receive(mouse(20, 30));
  receive(range(0, 5));
  expect(marker()).not.toBeNull();
  receive(encodeLeft());
  expect(marker()).toBeNull();
  expect(tints().length).toBeGreaterThan(0);
});

it("test_gone_hides_the_pointer_and_its_selection_at_once", () => {
  const { receive, mount } = setup();
  mount();
  receive(mouse(20, 30));
  receive(range(0, 5));
  receive(encodeGone());
  expect(marker()).toBeNull();
  expect(tints()).toHaveLength(0);
});

it("test_a_selection_alone_stays_past_the_still_pointer_hold", () => {
  const { receive, mount } = setup();
  mount();
  receive(mouse(20, 30));
  receive(range(0, 5));
  act(() => vi.advanceTimersByTime(30_000));
  expect(marker()).toBeNull();
  expect(tints().length).toBeGreaterThan(0);
  act(() => vi.advanceTimersByTime(600_000));
  expect(tints().length).toBeGreaterThan(0);
});

it("test_a_selection_is_drawn_apart_from_the_mouse_and_an_empty_range_clears_it", () => {
  const { receive, mount } = setup();
  mount();
  receive(mouse(20, 30));
  receive(range(0, 5));
  // The layer starts 10px in like the block, so the marker shows at the mouse's block offset.
  expect(at(marker())).toEqual({ x: 20, y: 30 });
  expect(tints().length).toBeGreaterThan(0);
  receive(range(3, 3));
  expect(tints()).toHaveLength(0);
  expect(at(marker())).toEqual({ x: 20, y: 30 });
});

it("test_a_selection_alone_shows_as_its_tint_with_no_marker", () => {
  const { receive, mount } = setup();
  mount();
  receive(range(0, 5));
  expect(marker()).toBeNull();
  expect(tints().length).toBeGreaterThan(0);
});

/** The marker's x at each animation frame over `ms`. */
function frames(ms: number): number[] {
  const xs: number[] = [];
  for (let time = 0; time < ms; time += 16) {
    act(() => vi.advanceTimersByTime(16));
    xs.push(at(marker()).x);
  }
  return xs;
}

it("test_the_pointer_plays_samples_back_one_interval_late_without_jumping", () => {
  const { receive, mount } = setup();
  mount();
  receive(mouse(20, 30));
  expect(at(marker()).x).toBe(20);
  receive(mouse(120, 30));
  // Nothing jumps on arrival: the marker sets off from where it shows.
  expect(at(marker()).x).toBe(20);
  const xs = frames(PLAYBACK_DELAY_MS + 32);
  const steps = xs.map((x, i) => x - (xs[i - 1] ?? 20));
  steps.forEach((step) => expect(step).toBeGreaterThanOrEqual(0));
  expect(Math.max(...steps)).toBeLessThan(25);
  expect(xs.at(-1)).toBe(120);
});

it("test_a_steady_8_hz_stream_moves_the_pointer_at_a_steady_speed", () => {
  const { receive, mount } = setup();
  mount();
  receive(mouse(0, 30));
  const xs: number[] = [];
  for (let sample = 1; sample <= 6; sample++) {
    receive(mouse(sample * 25, 30));
    xs.push(...frames(SAMPLE_INTERVAL_MS));
  }
  // Once the first segment has played, every frame covers about 25px per 125ms: 3.2px.
  const steps = xs.slice(16).map((x, i) => x - xs[15 + i]);
  steps.forEach((step) => expect(step).toBeCloseTo(3.2, 0));
});

it("test_a_sample_arriving_mid_glide_continues_from_the_displayed_position", () => {
  const { receive, mount } = setup();
  mount();
  receive(mouse(20, 30));
  receive(mouse(120, 30));
  frames(PLAYBACK_DELAY_MS / 2);
  const mid = at(marker()).x;
  expect(mid).toBeGreaterThan(20);
  expect(mid).toBeLessThan(120);
  receive(mouse(20, 30));
  // Heading back: the marker finishes the queued path first and turns, never jumping to
  // either end (a jump would be the whole 100px in one frame).
  const xs = [mid, ...frames(3 * PLAYBACK_DELAY_MS)];
  const steps = xs.slice(1).map((x, i) => Math.abs(x - xs[i]));
  expect(Math.max(...steps)).toBeLessThan(40);
  expect(Math.max(...xs)).toBeLessThan(140);
  expect(xs.at(-1)).toBe(20);
});

it("test_the_name_chip_uses_the_person_colour_and_its_ink", () => {
  const { receive, mount } = setup();
  mount();
  receive(mouse(20, 30));
  const chip = screen.getByText("Bo").closest<HTMLElement>(".live-pointer-name")!;
  expect(chip.style.background).toBe("var(--pointer-colour)");
  expect(chip.style.color).toBe("var(--pointer-ink)");
  const wrapper = chip.closest(".live-pointer-marker")!.parentElement!;
  expect(wrapper.style.getPropertyValue("--pointer-colour")).toBe(personColour(FEATURE, BO.person));
  expect(wrapper.style.getPropertyValue("--pointer-ink")).toBe(personInk(FEATURE, BO.person));
});

it("test_a_pointer_with_no_display_name_says_unnamed_and_never_the_person_id", () => {
  const { store, receive, mount } = setup();
  const frame = { type: "live_presence", feature: FEATURE, event: "presence_list" } as const;
  handlePresenceList(store, { ...frame, entries: [ME, { ...BO, name: "" }] });
  mount();
  receive(mouse(20, 30));
  const chip = document.querySelector<HTMLElement>(".live-pointer-name")!;
  expect(chip.textContent).toBe("Unnamed");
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
