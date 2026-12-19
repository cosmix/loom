// A hosted concept page with a leader the viewer follows and a bystander, for the tests of what a
// follower sees of the pointers and selections that arrive. The test file calls
// `installColumnTestHooks()` and `setUpPages()` and clears `forgetTextLayout()` after each test.
import { act, render, screen } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { createMemoryRouter, RouterProvider } from "react-router";
import { expect } from "vitest";

import hostedFixture from "@/plan/api/fixtures/server-info-hosted.json";
import { initClient } from "@/plan/api/client";
import { pageHref } from "@/plan/api/page-key";
import { serverInfoSchema } from "@/plan/api/schema";
import { ConceptRoute } from "@/plan/concept/concept-route";
import { cite, pageOf, sent } from "@/plan/concept/reading-column-fixtures";
import { loadPage, mark, pages } from "@/plan/concept/reading-column-harness";
import { docRel } from "@/plan/files/address";
import { planSocketAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { FollowController } from "./follow";
import { encodeFrame, FrameKind } from "./frames";
import {
  AnchorKind,
  encodeGone,
  encodeLeft,
  encodePointer,
  encodeSelection,
} from "./pointer-frames";
import { layOutText } from "./pointer-text-harness";
import { handlePresenceList, presenceRouteFeatureAtom } from "./presence-atoms";

export const FEATURE = "demo";
export const OVERVIEW = "overview/demo/product";
export const DETAIL = "demo/product/section_01";
export const LEADER_SLOT = 10;
export const OTHER_SLOT = 11;
export const LINE = 20;
export const LAST = "Last words.";
export const FIRST = "First sentence here.";
export const MIDDLE = "Overview opens.";
export const CITED = "Detail opens.";
/** The anchor ids the relay named for each sentence: the overview's three and the cited one. */
export const ANCHOR = { z: 1, a: 2, o: 3, x: 4 } as const;

export function setUpPages() {
  pages[OVERVIEW] = pageOf(OVERVIEW, [
    sent("a", FIRST),
    sent("o", MIDDLE, [cite("section_01", "x")], [mark("section_01", "Planning", 1)]),
    sent("z", LAST),
  ]);
  // A cited page is its own document, so its sentences' anchors name another path.
  pages[DETAIL] = { ...pageOf(DETAIL, [sent("x", CITED)]), path: "doc/product/demo/detail.md" };
}

function presenceEntry(person: string, name: string, slot: number, hue: number) {
  return {
    person,
    name,
    slot,
    role: "editor",
    sharing: true,
    claude: false,
    colour: { hue },
    away: false,
    location: { kind: "page", label: "Product overview" },
  } as const;
}

/**
 * Mounts the overview with both pages already in the store, so `render` mounts the column and the
 * pointer overlay and runs their effects inside act. Mounted later by a fetch, the overlay's
 * effects (its subscription to received pointers among them) could still be pending when a
 * test's first frame arrives, and a run opened at once would show its cited page loading. It
 * returns once the column's own requests are answered, so none lands mid-test and moves the text:
 * the last is the summary comments read, which the column stub answers not found.
 */
async function mountOverview(store: ReturnType<typeof createStore>) {
  loadPage(store, OVERVIEW, pages[OVERVIEW]);
  loadPage(store, DETAIL, pages[DETAIL]);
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
  expect(document.querySelector(".concept-paragraph")).not.toBeNull();
  await screen.findByText("Could not load summary comments", { exact: false });
}

export async function follower({ following = true } = {}) {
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
      presenceEntry("bo", "Bo", LEADER_SLOT, 40),
      presenceEntry("cy", "Cy", OTHER_SLOT, 200),
    ],
  });
  const key = (page: string, id: string) => `concept:${docRel(pages[page].path!)}#${id}`;
  const anchors: [number, string][] = [
    [ANCHOR.z, key(OVERVIEW, "z")],
    [ANCHOR.a, key(OVERVIEW, "a")],
    [ANCHOR.o, key(OVERVIEW, "o")],
    [ANCHOR.x, key(DETAIL, "x")],
  ];
  handlePresenceList(store, { ...frame, event: "anchors", anchors });
  await mountOverview(store);
  const column = document.querySelector(".concept-column")!;
  const text = layOutText(column, { left: 0, top: 100, width: 800, char: 10, line: LINE });
  /** Where the marker for `mouse(y)` shows: from the last sentence's first character. */
  const spot = (y: number) => {
    const start = text.rectOf(LAST);
    return { x: start.left + 0.25 * LINE, y: start.top + y * LINE };
  };
  if (following) act(() => handlePresenceList(store, { ...frame, event: "follow", target: "bo" }));

  const relay = (bytes: Uint8Array, slot = LEADER_SLOT) => Uint8Array.of(slot, 0, ...bytes);
  const receive = (frameKind: FrameKind, bytes: Uint8Array) =>
    act(() => fake.receiveBinary(encodeFrame(frameKind, 0, bytes).buffer as ArrayBuffer));
  const view = (open: [string, string | null][]) => {
    const json = { route: pageHref(OVERVIEW), mode: "concept", editor: false, chat: null };
    const body = new TextEncoder().encode(JSON.stringify({ ...json, anchor: null, open }));
    receive(FrameKind.View, relay(body));
  };
  const mouse = (y: number, slot = LEADER_SLOT) => {
    const at = { x: 0.25, y };
    const body = encodePointer({ kind: AnchorKind.Concept, anchor: 1, offset: 0, at });
    receive(FrameKind.Pointer, relay(body, slot));
  };
  /** The text from `[anchor, offset]` to `[anchor, offset]`, selected; equal ends clear it. */
  const span = (from: [number, number], to: [number, number], slot = LEADER_SLOT) => {
    const [start, end] = [from, to].map(([anchor, offset]) => ({ anchor, offset }));
    const body = encodeSelection({ kind: AnchorKind.Concept, start, end });
    receive(FrameKind.Pointer, relay(body, slot));
  };
  /** The characters `start` to `end` of the last sentence, selected; equal ends clear it. */
  const select = (start: number, end: number, slot = LEADER_SLOT) =>
    span([ANCHOR.z, start], [ANCHOR.z, end], slot);
  /** The viewer is listed as present, so their own pointer and selection go out. */
  const share = () =>
    act(() => {
      store.set(youAtom, serverInfoSchema.parse(hostedFixture).you);
      handlePresenceList(store, {
        ...frame,
        event: "presence_list",
        entries: [
          presenceEntry("ada", "Ada", 1, 300),
          presenceEntry("bo", "Bo", LEADER_SLOT, 40),
          presenceEntry("cy", "Cy", OTHER_SLOT, 200),
        ],
      });
    });
  const left = (slot = LEADER_SLOT) => receive(FrameKind.Pointer, relay(encodeLeft(), slot));
  const gone = (slot = LEADER_SLOT) => receive(FrameKind.Pointer, relay(encodeGone(), slot));
  return { store, fake, view, mouse, select, span, share, left, gone, spot, text };
}

/** Every marker on screen, as the client position its transform draws it at. */
export const markers = () =>
  [...document.querySelectorAll<HTMLElement>(".live-pointer-marker")].map((marker) => {
    const [x, y] = /translate\(([-\d.]+)px, ([-\d.]+)px\)/.exec(marker.style.transform)!.slice(1);
    return { x: Number(x), y: Number(y) };
  });

/** The name on each marker on screen. */
export const named = () =>
  [...document.querySelectorAll(".live-pointer-name")].map((name) => name.textContent);

/** Every tint box on screen, rounded to whole pixels, top to bottom. */
export function tintBoxes(): { left: number; top: number; width: number }[] {
  return [...document.querySelectorAll<HTMLElement>(".live-pointer-selection")].map((piece) => ({
    left: Math.round(parseFloat(piece.style.left)),
    top: Math.round(parseFloat(piece.style.top)),
    width: Math.round(parseFloat(piece.style.width)),
  }));
}

/**
 * The selection tint on screen as one box: the leftmost edge and the summed width of its pieces
 * (one per character in the test layout), or null when nothing is tinted.
 */
export function tint(): { left: number; width: number } | null {
  const pieces = [...document.querySelectorAll<HTMLElement>(".live-pointer-selection")].map(
    (piece) => ({ left: parseFloat(piece.style.left), width: parseFloat(piece.style.width) }),
  );
  if (pieces.length === 0) return null;
  return {
    left: Math.min(...pieces.map((piece) => piece.left)),
    width: pieces.reduce((sum, piece) => sum + piece.width, 0),
  };
}
