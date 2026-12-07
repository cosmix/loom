// A followed person's pointer is a fraction of the box it was measured in. When their open
// summaries change, the follower's paragraph resizes with them, so the held fraction would draw
// the marker in the wrong place until their next mouse move. It is hidden until then.
import { act, cleanup, render, waitFor } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import hostedFixture from "@/plan/api/fixtures/server-info-hosted.json";
import { initClient } from "@/plan/api/client";
import { pageHref } from "@/plan/api/page-key";
import { serverInfoSchema } from "@/plan/api/schema";
import { ConceptRoute } from "@/plan/concept/concept-route";
import { cite, pageOf, sent } from "@/plan/concept/reading-column-fixtures";
import { installColumnTestHooks, mark, pages } from "@/plan/concept/reading-column-harness";
import { openRunsAtom } from "@/plan/concept/view-state";
import { docRel } from "@/plan/files/address";
import { planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { FollowController } from "./follow";
import { encodeFrame, FrameKind } from "./frames";
import { AnchorKind, encodePointer } from "./pointer-frames";
import { LAYOUT_SETTLE_MS } from "./pointer-receive";
import { followTargetAtom, handlePresenceList, presenceRouteFeatureAtom } from "./presence-atoms";

installColumnTestHooks();

const FEATURE = "demo";
const OVERVIEW = "overview/demo/product";
const DETAIL = "demo/product/section_01";
const LEADER_SLOT = 10;
const TOP = 100;
const HEIGHT = 100;

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

beforeEach(() => {
  pages[OVERVIEW] = pageOf(OVERVIEW, [
    sent("a", "First sentence here."),
    sent("o", "Overview opens.", [cite("section_01", "x")], [mark("section_01", "Planning", 1)]),
  ]);
  pages[DETAIL] = pageOf(DETAIL, [sent("x", "Detail opens.")]);
});

/** The paragraph is `HEIGHT` tall and gains `HEIGHT` for each run open in it. */
function layOut() {
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    if (this.matches(".concept-column")) return new DOMRect(0, 0, 800, 700);
    if (!this.matches(".concept-paragraph")) return new DOMRect();
    const runs = this.querySelectorAll("[role=group]").length;
    return new DOMRect(0, TOP, 800, HEIGHT * (1 + runs));
  });
}

async function follower({ following = true } = {}) {
  const store = createStore();
  initClient(store);
  const fake = fakePlanSocket();
  store.set(serverInfoAtom, serverInfoSchema.parse(hostedFixture));
  store.set(planSocketAtom, fake.socket);
  store.set(presenceRouteFeatureAtom, FEATURE);
  const frame = { type: "live_presence", feature: FEATURE } as const;
  handlePresenceList(store, {
    ...frame,
    event: "presence_list",
    entries: [
      {
        person: "bo",
        name: "Bo",
        slot: LEADER_SLOT,
        role: "editor",
        sharing: true,
        claude: false,
        colour: { hue: 40 },
        away: false,
        location: { kind: "page", label: "Product overview" },
      },
    ],
  });
  const key = `concept:${docRel(pages[OVERVIEW].path!)}#a`;
  handlePresenceList(store, { ...frame, event: "anchors", anchors: [[1, key]] });
  const router = createMemoryRouter(
    [
      {
        path: "*",
        element: (
          <>
            <FollowController feature={FEATURE} />
            <main>
              <ConceptRoute />
            </main>
          </>
        ),
      },
    ],
    { initialEntries: [pageHref(OVERVIEW)] },
  );
  render(
    <Provider store={store}>
      <RouterProvider router={router} />
    </Provider>,
  );
  await waitFor(() => expect(document.querySelector(".concept-paragraph")).not.toBeNull());
  layOut();
  if (following) act(() => handlePresenceList(store, { ...frame, event: "follow", target: "bo" }));

  const relay = (bytes: Uint8Array) => Uint8Array.of(LEADER_SLOT, 0, ...bytes);
  const view = (open: [string, string | null][]) => {
    const json = { route: pageHref(OVERVIEW), mode: "concept", editor: false, chat: null };
    const body = new TextEncoder().encode(JSON.stringify({ ...json, anchor: null, open }));
    act(() =>
      fake.receiveBinary(encodeFrame(FrameKind.View, 0, relay(body)).buffer as ArrayBuffer),
    );
  };
  const mouse = (y: number) => {
    const at = { x: 0.25, y };
    const body = encodePointer({ kind: AnchorKind.Concept, anchor: 1, offset: 0, at });
    act(() =>
      fake.receiveBinary(encodeFrame(FrameKind.Pointer, 0, relay(body)).buffer as ArrayBuffer),
    );
  };
  return { store, view, mouse };
}

/** Every marker on screen, as the client position its transform draws it at. */
const markers = () =>
  [...document.querySelectorAll<HTMLElement>(".live-pointer-marker")].map((marker) => {
    const [x, y] = /translate\(([-\d.]+)px, ([-\d.]+)px\)/.exec(marker.style.transform)!.slice(1);
    return { x: Number(x), y: Number(y) };
  });

it("test_a_mouse_sample_is_hidden_when_the_leader_opens_a_run_until_a_fresh_one_arrives", async () => {
  const { view, mouse } = await follower();
  view([]);
  mouse(0.5);
  expect(markers()).toEqual([{ x: 200, y: TOP + 0.5 * HEIGHT }]);

  view([["o", null]]);
  expect(markers()).toEqual([]);
  mouse(0.25);
  expect(markers()).toEqual([{ x: 200, y: TOP + 0.25 * 2 * HEIGHT }]);
});

it("test_a_mouse_sample_is_hidden_when_the_leader_folds_a_run_until_a_fresh_one_arrives", async () => {
  const { view, mouse } = await follower();
  view([["o", null]]);
  mouse(0.5);
  expect(markers()).toEqual([{ x: 200, y: TOP + 0.5 * 2 * HEIGHT }]);

  view([]);
  expect(markers()).toEqual([]);
  mouse(0.25);
  expect(markers()).toEqual([{ x: 200, y: TOP + 0.25 * HEIGHT }]);
});

it("test_a_hidden_pointer_comes_back_after_the_bound_when_no_fresh_sample_arrives", async () => {
  const { view, mouse } = await follower();
  view([]);
  mouse(0.5);
  vi.useFakeTimers();
  view([["o", null]]);
  expect(markers()).toEqual([]);

  act(() => vi.advanceTimersByTime(LAYOUT_SETTLE_MS - 1));
  expect(markers()).toEqual([]);
  act(() => vi.advanceTimersByTime(1));
  expect(markers()).toEqual([{ x: 200, y: TOP + 0.5 * 2 * HEIGHT }]);
});

it("test_a_sample_that_arrived_just_before_the_view_frame_is_hidden_no_longer_than_the_bound", async () => {
  const { view, mouse } = await follower();
  view([]);
  vi.useFakeTimers();
  // The leader's re-measure can win the race with its own view frame.
  mouse(0.25);
  view([["o", null]]);
  expect(markers()).toEqual([]);
  act(() => vi.advanceTimersByTime(LAYOUT_SETTLE_MS));
  expect(markers()).toHaveLength(1);
});

it("test_a_layout_change_on_another_page_leaves_the_pointer_in_place", async () => {
  const { store, view, mouse } = await follower();
  view([]);
  mouse(0.5);
  const run = { level: 0 as const, sentenceId: "x", restsOn: [], parent: null };
  act(() => store.set(openRunsAtom(DETAIL), [run]));
  expect(markers()).toEqual([{ x: 200, y: TOP + 0.5 * HEIGHT }]);
});

it("test_a_viewer_not_following_keeps_a_pointer_when_their_own_runs_change", async () => {
  const { store, mouse } = await follower({ following: false });
  expect(store.get(followTargetAtom)).toBeNull();
  mouse(0.5);
  expect(markers()).toEqual([{ x: 200, y: TOP + 0.5 * HEIGHT }]);
  const run = { level: 0 as const, sentenceId: "o", restsOn: [], parent: null };
  act(() => store.set(openRunsAtom(OVERVIEW), [run]));
  // The sample was measured in the sharer's layout, not this viewer's: the marker moves with
  // the text it points at, like any marker when the page reflows.
  expect(markers()).toEqual([{ x: 200, y: TOP + 0.5 * 2 * HEIGHT }]);
});
