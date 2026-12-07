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
const RUN = "[data-src]";
const frame = { type: "live_presence", feature: FEATURE } as const;

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

/** A document whose text scrolls in its own pane inside the reading region, under a heading. */
function tab() {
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
            <h1>Index</h1>
            <div data-pane style={{ overflowY: "auto" }}>
              <div data-doc-container>
                <p className="md" data-src="0">
                  First paragraph text.
                </p>
                <p className="md" data-src="100">
                  Second paragraph text.
                </p>
              </div>
            </div>
          </div>
        </main>
      </MemoryRouter>
    </Provider>,
  );
  return { ...fake, store };
}

function scrollable(element: HTMLElement) {
  let scrollTop = 0;
  Object.defineProperty(element, "scrollTop", {
    configurable: true,
    get: () => scrollTop,
    set: (value: number) => {
      scrollTop = value;
    },
  });
  const scrollTo = vi.fn(({ top = 0 }: ScrollToOptions) => (scrollTop = top));
  Object.defineProperty(element, "scrollTo", { configurable: true, value: scrollTo });
  return scrollTo;
}

/**
 * The region starts at 0 and shows 400px; the pane starts `paneTop` below it. Paragraph i starts
 * 200px further down the pane than the one before it, and each of its characters is a 10px line.
 */
function layOut(paneTop = 100) {
  const region = document.querySelector<HTMLElement>("[data-reading-scroll]")!;
  const pane = document.querySelector<HTMLElement>("[data-pane]")!;
  const scrolls = { region: scrollable(region), pane: scrollable(pane) };
  const runTop = (run: Element) =>
    paneTop +
    50 +
    200 * [...pane.querySelectorAll(RUN)].indexOf(run) -
    pane.scrollTop -
    region.scrollTop;
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    if (this === region) return new DOMRect(0, 0, 800, 400);
    if (this === pane) return new DOMRect(0, paneTop - region.scrollTop, 800, 300);
    return this.matches(RUN) ? new DOMRect(0, runTop(this), 800, 200) : new DOMRect();
  });
  const createRange = document.createRange.bind(document);
  vi.spyOn(document, "createRange").mockImplementation(() => {
    const range = createRange();
    range.getBoundingClientRect = () => {
      const run = range.startContainer.parentElement?.closest(RUN);
      return run ? new DOMRect(0, runTop(run) + 10 * range.startOffset, 8, 10) : new DOMRect();
    };
    return range;
  });
  return { pane, scrolls };
}

/** What the server relays for a view frame the leader sent: the leader's slot, then the view. */
function relayed(sent: Uint8Array): ArrayBuffer {
  const view = decodeFrame(sent)!;
  const payload = new Uint8Array(2 + view.payload.length);
  new DataView(payload.buffer).setUint16(0, LEADER_SLOT, true);
  payload.set(view.payload, 2);
  return new Uint8Array(encodeFrame(FrameKind.View, 0, payload)).buffer;
}

it("test_a_leader_scroll_in_a_document_pane_moves_the_followers_pane", async () => {
  const leader = tab();
  act(() =>
    handlePresenceList(leader.store, {
      ...frame,
      event: "following",
      followers: [{ person: "ada", name: "Ada" }],
    }),
  );
  const { pane } = layOut();
  leader.sendBinary.mockClear();
  // Only the pane scrolls: the second paragraph's fourth line is the first under its top edge.
  pane.scrollTop = 280;
  fireEvent.scroll(pane);
  await waitFor(() => expect(leader.sendBinary).toHaveBeenCalled());
  const [sent] = leader.sendBinary.mock.calls.at(-1)!;
  const view = JSON.parse(new TextDecoder().decode(decodeFrame(sent)!.payload));
  expect(view.anchor).toEqual({ scope: null, offset: 103 });
  cleanup();
  vi.restoreAllMocks();

  const follower = tab();
  const { scrolls } = layOut();
  act(() => handlePresenceList(follower.store, { ...frame, event: "follow", target: "bo" }));
  follower.receiveBinary(relayed(sent));
  await waitFor(() =>
    expect(scrolls.pane).toHaveBeenLastCalledWith({ top: 280, behavior: "instant" }),
  );
  expect(scrolls.region).toHaveBeenLastCalledWith({ top: 0, behavior: "instant" });
  expect(follower.store.get(followTargetAtom)).toBe("bo");
});

function receiveView(follower: ReturnType<typeof tab>, offset: number) {
  act(() => handlePresenceList(follower.store, { ...frame, event: "follow", target: "bo" }));
  const view = { route: FILE, mode: "file", editor: false, chat: null };
  const bytes = new TextEncoder().encode(
    JSON.stringify({ ...view, anchor: { scope: null, offset } }),
  );
  follower.receiveBinary(relayed(new Uint8Array(encodeFrame(FrameKind.View, 0, bytes))));
}

it("test_the_region_brings_a_pane_below_its_view_into_it", async () => {
  const follower = tab();
  // The pane starts under the region's 400px view, as on a short window.
  const { scrolls } = layOut(500);
  receiveView(follower, 103);
  await waitFor(() =>
    expect(scrolls.region).toHaveBeenLastCalledWith({ top: 500, behavior: "instant" }),
  );
  expect(scrolls.pane).toHaveBeenLastCalledWith({ top: 280, behavior: "instant" });
});

it("test_the_follower_keeps_the_anchor_in_place_while_the_page_grows_above_it", async () => {
  const follower = tab();
  const { scrolls } = layOut();
  receiveView(follower, 103);
  await waitFor(() =>
    expect(scrolls.pane).toHaveBeenLastCalledWith({ top: 280, behavior: "instant" }),
  );

  // A run loading above the anchor pushes the text down by a paragraph.
  const loaded = document.createElement("p");
  loaded.className = "md";
  loaded.dataset.src = "50";
  loaded.textContent = "Loaded later.";
  document.querySelector("[data-doc-container]")!.prepend(loaded);
  await waitFor(() =>
    expect(scrolls.pane).toHaveBeenLastCalledWith({ top: 480, behavior: "instant" }),
  );
  expect(follower.store.get(followTargetAtom)).toBe("bo");
});

it("test_changes_outside_the_reading_root_do_not_reapply_the_anchor", async () => {
  const follower = tab();
  const { scrolls } = layOut();
  receiveView(follower, 103);
  await waitFor(() =>
    expect(scrolls.pane).toHaveBeenLastCalledWith({ top: 280, behavior: "instant" }),
  );
  const applied = scrolls.pane.mock.calls.length;
  const nextFrame = () => new Promise((done) => requestAnimationFrame(done));
  await nextFrame();

  // An avatar arriving in the page around the document moves none of its text.
  const avatar = document.createElement("span");
  avatar.textContent = "Ada";
  document.querySelector("[data-reading-scroll]")!.prepend(avatar);
  avatar.textContent = "Ada L";
  await nextFrame();
  await nextFrame();
  expect(scrolls.pane).toHaveBeenCalledTimes(applied);
});
