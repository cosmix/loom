import { act, cleanup, fireEvent, render, waitFor } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import hostedFixture from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { FollowController } from "./follow";
import { decodeFrame, encodeFrame, FrameKind } from "./frames";
import { followTargetAtom, handlePresenceList, presenceRouteFeatureAtom } from "./presence-atoms";

const FEATURE = "alpha";
const FILE = "/f/alpha/source/product/alpha/index.md";
const LEADER_SLOT = 10;
const PARAGRAPHS = 30;
const CHARS = 40;
const LINE = 20;
const GAP = 20;
const frame = { type: "live_presence", feature: FEATURE } as const;

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  document.getSelection()?.removeAllRanges();
});

/**
 * A window's layout: the reading region is `height` tall, a sticky header `header` tall sits at
 * its top, and each paragraph wraps `perLine` characters to a 20px line (a narrower window holds
 * fewer), with 20px between paragraphs. Paragraph i holds source offsets 100i to 100i + 39.
 */
type Window = { height: number; perLine: number; header: number };

function tab(header: number, aside = false) {
  const store = createStore();
  const fake = fakePlanSocket();
  store.set(serverInfoAtom, serverInfoSchema.parse(hostedFixture));
  store.set(planSocketAtom, fake.socket);
  store.set(presenceRouteFeatureAtom, FEATURE);
  handlePresenceList(store, {
    ...frame,
    event: "presence_list",
    entries: ["Bo", "Ada"].map((name, index) => ({
      person: name.toLowerCase(),
      name,
      slot: LEADER_SLOT + index,
      role: "editor" as const,
      sharing: false,
      claude: false,
      colour: { hue: (index + 1) * 40 },
      away: false,
      location: { kind: "page", label: "Product overview" },
    })),
  });
  render(
    <Provider store={store}>
      <MemoryRouter initialEntries={[FILE]}>
        <FollowController feature={FEATURE} />
        <main>
          <div data-reading-scroll>
            {header > 0 && <div data-header style={{ position: "sticky", top: 0 }} />}
            {aside && <nav data-aside style={{ position: "sticky", top: 0 }} />}
            <div data-doc-container>
              {Array.from({ length: PARAGRAPHS }, (_, index) => (
                <p key={index} className="md" data-src={String(100 * index)}>
                  {"x".repeat(CHARS)}
                </p>
              ))}
            </div>
          </div>
        </main>
      </MemoryRouter>
    </Provider>,
  );
  return { ...fake, store };
}

function layOut(window: Window) {
  const region = document.querySelector<HTMLElement>("[data-reading-scroll]")!;
  let scrollTop = 0;
  Object.defineProperty(region, "scrollTop", {
    configurable: true,
    get: () => scrollTop,
    set: (value: number) => {
      scrollTop = value;
    },
  });
  const scrollTo = vi.fn(({ top = 0 }: ScrollToOptions) => (scrollTop = top));
  Object.defineProperty(region, "scrollTo", { configurable: true, value: scrollTo });
  const paragraphs = [...region.querySelectorAll("p")];
  const pitch = () => Math.ceil(CHARS / window.perLine) * LINE + GAP;
  const top = (paragraph: Element) =>
    window.header + paragraphs.indexOf(paragraph as HTMLParagraphElement) * pitch() - scrollTop;
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    if (this === region) return new DOMRect(0, 0, 800, window.height);
    if (this.matches("[data-header]")) return new DOMRect(0, 0, 800, window.header);
    // A spine pinned beside the text, as tall as the view.
    if (this.matches("[data-aside]")) return new DOMRect(800, 0, 200, window.height);
    if (this.matches("[data-doc-container]")) {
      return new DOMRect(0, window.header - scrollTop, 800, PARAGRAPHS * pitch());
    }
    if (this.matches("p")) return new DOMRect(0, top(this), 800, pitch() - GAP);
    return new DOMRect();
  });
  const createRange = document.createRange.bind(document);
  vi.spyOn(document, "createRange").mockImplementation(() => {
    const range = createRange();
    range.getBoundingClientRect = () => {
      const paragraph = range.startContainer.parentElement?.closest("p");
      if (!paragraph) return new DOMRect();
      const line = Math.floor(range.startOffset / window.perLine);
      return new DOMRect(0, top(paragraph) + LINE * line, 8, LINE);
    };
    return range;
  });
  /** Where the text at a source offset shows in this window: the top and bottom of its line. */
  const lineOf = (offset: number) => {
    const paragraph = paragraphs[Math.floor(offset / 100)]!;
    const line = Math.floor((offset % 100) / window.perLine);
    return { top: top(paragraph) + LINE * line, bottom: top(paragraph) + LINE * (line + 1) };
  };
  return { region, scrollTo, lineOf, scroll: (value: number) => (scrollTop = value) };
}

type Sent = Uint8Array;

/** The leader scrolls to `scrollTop`, then points at `pointer` if given; returns the last frame. */
async function lead(window: Window, scrollTop: number, pointer?: { x: number; y: number }) {
  const leader = tab(window.header);
  act(() =>
    handlePresenceList(leader.store, {
      ...frame,
      event: "following",
      followers: [{ person: "ada", name: "Ada" }],
    }),
  );
  const layout = layOut(window);
  leader.sendBinary.mockClear();
  layout.scroll(scrollTop);
  fireEvent.scroll(layout.region);
  if (pointer) {
    await waitFor(() => expect(leader.sendBinary).toHaveBeenCalled());
    leader.sendBinary.mockClear();
    const { x: clientX, y: clientY } = pointer;
    document.dispatchEvent(new MouseEvent("pointermove", { bubbles: true, clientX, clientY }));
  }
  await waitFor(() => expect(leader.sendBinary).toHaveBeenCalled());
  const [sent] = leader.sendBinary.mock.calls.at(-1)! as [Sent];
  cleanup();
  vi.restoreAllMocks();
  return sent;
}

function viewOf(sent: Sent) {
  return JSON.parse(new TextDecoder().decode(decodeFrame(sent)!.payload));
}

/** What the server relays for a view frame the leader sent: the leader's slot, then the view. */
function relayed(sent: Sent): ArrayBuffer {
  const view = decodeFrame(sent)!;
  const payload = new Uint8Array(2 + view.payload.length);
  new DataView(payload.buffer).setUint16(0, LEADER_SLOT, true);
  payload.set(view.payload, 2);
  return new Uint8Array(encodeFrame(FrameKind.View, 0, payload)).buffer;
}

function follow(window: Window, sent: Sent, following = true, aside = false) {
  const follower = tab(window.header, aside);
  const layout = layOut(window);
  if (following) {
    act(() => handlePresenceList(follower.store, { ...frame, event: "follow", target: "bo" }));
  }
  follower.receiveBinary(relayed(sent));
  return { ...follower, ...layout };
}

const nextFrame = () => new Promise((done) => requestAnimationFrame(done));

/** A leader 900px tall with the pointer on the third line of paragraph 18, near their bottom. */
async function tallLeader() {
  const sent = await lead({ height: 900, perLine: 10, header: 0 }, 1000, { x: 100, y: 850 });
  expect(viewOf(sent)).toMatchObject({
    anchor: { scope: null, offset: 1000 },
    end: { scope: null, offset: 1839 },
    focus: { scope: null, offset: 1820 },
  });
  return sent;
}

it("test_a_shorter_follower_shows_the_line_the_leader_points_at", async () => {
  const sent = await tallLeader();
  const follower = follow({ height: 500, perLine: 10, header: 0 }, sent);
  await waitFor(() => {
    const line = follower.lineOf(1820);
    expect(line.top).toBeGreaterThanOrEqual(0);
    expect(line.bottom).toBeLessThanOrEqual(500);
  });
  // The view moves no further than the end of the leader's view.
  expect(follower.region.scrollTop).toBe(1380);
  expect(follower.store.get(followTargetAtom)).toBe("bo");
});

it("test_a_taller_follower_aligns_the_tops_and_marks_where_the_leaders_view_ends", async () => {
  const sent = await tallLeader();
  const follower = follow({ height: 1200, perLine: 10, header: 0 }, sent);
  await waitFor(() =>
    expect(follower.scrollTo).toHaveBeenLastCalledWith({ top: 1000, behavior: "instant" }),
  );
  await nextFrame();
  expect(follower.region.scrollTop).toBe(1000);
  const edge = await waitFor(() => document.querySelector<HTMLElement>(".live-follow-edge")!);
  expect(edge.style.top).toBe(`${follower.lineOf(1839).bottom}px`);
  expect(edge.getAttribute("aria-hidden")).toBe("true");

  act(() => follower.store.set(followTargetAtom, null));
  await waitFor(() => expect(document.querySelector(".live-follow-edge")).toBeNull());
});

it("test_a_follower_whose_text_wraps_onto_more_lines_shows_the_leaders_focus", async () => {
  const sent = await lead({ height: 600, perLine: 10, header: 0 }, 1000, { x: 100, y: 550 });
  expect(viewOf(sent).focus).toEqual({ scope: null, offset: 1520 });
  // A narrower window: five characters to a line, so each paragraph is twice as tall.
  const follower = follow({ height: 600, perLine: 5, header: 0 }, sent);
  await waitFor(() => {
    const line = follower.lineOf(1520);
    expect(line.top).toBeGreaterThanOrEqual(0);
    expect(line.bottom).toBeLessThanOrEqual(600);
  });
  expect(follower.lineOf(1000).top).toBeLessThan(0);
});

it("test_the_view_top_sits_under_each_windows_own_sticky_header", async () => {
  // The leader's header covers 60px: the first text they see starts under it.
  const sent = await lead({ height: 900, perLine: 10, header: 60 }, 1000);
  expect(viewOf(sent).anchor).toEqual({ scope: null, offset: 1000 });

  const follower = follow({ height: 900, perLine: 10, header: 90 }, sent);
  await waitFor(() => expect(follower.lineOf(1000).top).toBe(90));
});

it("test_a_pinned_box_beside_the_text_covers_none_of_it", async () => {
  const sent = await tallLeader();
  const follower = follow({ height: 1200, perLine: 10, header: 0 }, sent, true, true);
  await waitFor(() => expect(follower.lineOf(1000).top).toBe(0));
  await nextFrame();
  expect(follower.region.scrollTop).toBe(1000);
});

it("test_a_follower_resize_reapplies_the_leaders_view", async () => {
  const sent = await tallLeader();
  const window = { height: 1200, perLine: 10, header: 0 };
  const follower = follow(window, sent);
  await waitFor(() => expect(follower.region.scrollTop).toBe(1000));
  window.height = 500;
  fireEvent(globalThis.window, new Event("resize"));
  await waitFor(() => expect(follower.region.scrollTop).toBe(1380));
});

it("test_a_followers_own_scroll_ends_the_follow_and_later_changes_move_nothing", async () => {
  const sent = await tallLeader();
  const window = { height: 1200, perLine: 10, header: 0 };
  const follower = follow(window, sent);
  await waitFor(() => expect(follower.region.scrollTop).toBe(1000));
  fireEvent.wheel(follower.region);
  await waitFor(() => expect(follower.store.get(followTargetAtom)).toBeNull());
  const calls = follower.scrollTo.mock.calls.length;
  window.height = 500;
  fireEvent(globalThis.window, new Event("resize"));
  await nextFrame();
  await nextFrame();
  expect(follower.scrollTo).toHaveBeenCalledTimes(calls);
});

it("test_a_tab_that_follows_nobody_ignores_views", async () => {
  const sent = await tallLeader();
  const reader = follow({ height: 500, perLine: 10, header: 0 }, sent, false);
  await nextFrame();
  await nextFrame();
  expect(reader.scrollTo).not.toHaveBeenCalled();
  expect(document.querySelector(".live-follow-edge")).toBeNull();
});

it("test_a_selection_in_view_is_the_focus_when_the_pointer_is_away", async () => {
  const leader = tab(0);
  act(() =>
    handlePresenceList(leader.store, {
      ...frame,
      event: "following",
      followers: [{ person: "ada", name: "Ada" }],
    }),
  );
  const layout = layOut({ height: 900, perLine: 10, header: 0 });
  layout.scroll(1000);
  const text = document.querySelectorAll("p")[17]!.firstChild!;
  const range = document.createRange();
  range.setStart(text, 2);
  range.setEnd(text, 31);
  leader.sendBinary.mockClear();
  document.getSelection()!.addRange(range);
  fireEvent.scroll(layout.region);
  await waitFor(() => expect(leader.sendBinary).toHaveBeenCalled());
  const [sent] = leader.sendBinary.mock.calls.at(-1)! as [Sent];
  expect(viewOf(sent).focus).toEqual({ scope: null, offset: 1731 });
});

it("test_a_selection_ending_in_an_element_still_sends_the_leaders_view", async () => {
  const leader = tab(0);
  act(() =>
    handlePresenceList(leader.store, {
      ...frame,
      event: "following",
      followers: [{ person: "ada", name: "Ada" }],
    }),
  );
  const layout = layOut({ height: 900, perLine: 10, header: 0 });
  layout.scroll(1000);
  const errors: unknown[] = [];
  const onError = (event: ErrorEvent) => errors.push(event.error);
  globalThis.addEventListener("error", onError);
  // A whole paragraph selected: the focus is the paragraph with an index past its last child.
  const range = document.createRange();
  range.selectNodeContents(document.querySelectorAll("p")[17]!);
  leader.sendBinary.mockClear();
  document.getSelection()!.addRange(range);
  fireEvent.scroll(layout.region);
  await waitFor(() => expect(leader.sendBinary).toHaveBeenCalled());
  globalThis.removeEventListener("error", onError);
  const [sent] = leader.sendBinary.mock.calls.at(-1)! as [Sent];
  expect(viewOf(sent)).toMatchObject({ anchor: { scope: null, offset: 1000 }, focus: null });
  expect(errors).toEqual([]);
});
