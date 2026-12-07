import { act, cleanup, fireEvent, render, waitFor, within } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { createMemoryRouter, RouterProvider } from "react-router";
import { expect, it, vi } from "vitest";

import { initClient } from "@/plan/api/client";
import { pageHref } from "@/plan/api/page-key";
import { ConceptRoute } from "@/plan/concept/concept-route";
import { cite, pageOf, S1, sent, src } from "@/plan/concept/reading-column-fixtures";
import { installColumnTestHooks, mark, pages } from "@/plan/concept/reading-column-harness";
import { planSocketAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { FollowController } from "./follow";
import { decodeFrame, encodeFrame, FrameKind } from "./frames";
import { followTargetAtom, handlePresenceList, presenceRouteFeatureAtom } from "./presence-atoms";

installColumnTestHooks();

const FEATURE = "demo";
const OVERVIEW = "overview/demo/product";
const DETAIL = "demo/product/section_01";
const LEADER_SLOT = 10;

/**
 * One planner tab: the follow controller beside the concept route at `start`. Both tabs share
 * this test's window, so the leader's column sits outside `main`: a click in it would otherwise
 * count as the follower clicking into the text, which stops a follow.
 */
function tab(start: string, region: "main" | "section") {
  const store = createStore();
  initClient(store);
  const fake = fakePlanSocket();
  store.set(planSocketAtom, fake.socket);
  store.set(presenceRouteFeatureAtom, FEATURE);
  handlePresenceList(store, {
    type: "live_presence",
    event: "presence_list",
    feature: FEATURE,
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
  const Region = region;
  const element = (
    <>
      <FollowController feature={FEATURE} />
      <Region aria-label="Page">
        <ConceptRoute />
      </Region>
    </>
  );
  const router = createMemoryRouter([{ path: "*", element }], {
    initialEntries: [pageHref(start)],
  });
  const { container } = render(
    <Provider store={store}>
      <RouterProvider router={router} />
    </Provider>,
  );
  return { ...fake, store, root: within(container), container };
}

/** What the server relays for a view frame the leader sent: the leader's slot, then the view. */
function relayed(sent: Uint8Array): ArrayBuffer {
  const view = decodeFrame(sent);
  const payload = new Uint8Array(2 + view!.payload.length);
  new DataView(payload.buffer).setUint16(0, LEADER_SLOT, true);
  payload.set(view!.payload, 2);
  return new Uint8Array(encodeFrame(FrameKind.View, 0, payload)).buffer;
}

/** Bo leads from the overview; Ada starts on the cited summary page and follows Bo. */
function followedSession() {
  const marks = [mark("section_01", "Planning", 1)];
  pages[OVERVIEW] = pageOf(OVERVIEW, [
    sent("o", "Overview opens.", [cite("section_01", "x")], marks),
  ]);
  pages[DETAIL] = pageOf(DETAIL, [sent("x", "Detail opens.", [src(S1, "intro")])]);
  const leader = tab(OVERVIEW, "section");
  const follower = tab(DETAIL, "main");
  const feature = { type: "live_presence", feature: FEATURE } as const;
  act(() =>
    handlePresenceList(leader.store, {
      ...feature,
      event: "following",
      followers: [{ person: "ada", name: "Ada" }],
    }),
  );
  act(() => handlePresenceList(follower.store, { ...feature, event: "follow", target: "bo" }));
  const deliver = async () => {
    await waitFor(() => expect(leader.sendBinary).toHaveBeenCalled());
    for (const [sent] of leader.sendBinary.mock.calls.splice(0)) {
      follower.receiveBinary(relayed(sent));
    }
  };
  return { leader, follower, deliver };
}

/** The runs a tab shows open: each open run is a group in the reading column. */
const openRuns = (container: HTMLElement) =>
  [...container.querySelectorAll(".concept-column [role=group]")].map((run) =>
    run.getAttribute("data-focus"),
  );

it("test_mirrors_runs_the_leader_opens_and_folds_in_the_reading_column", async () => {
  const { leader, follower, deliver } = followedSession();
  await deliver();
  await follower.root.findByRole("button", { name: /^Overview opens/ });

  fireEvent.click(await leader.root.findByRole("button", { name: /^Overview opens/ }));
  await deliver();
  await follower.root.findByRole("group", { name: /^Detail of/ });

  fireEvent.click(await leader.root.findByRole("button", { name: /^Detail opens/ }));
  await deliver();
  expect(openRuns(leader.container)).toEqual(["s||o", "s|o|x"]);
  await waitFor(() => expect(openRuns(follower.container)).toEqual(["s||o", "s|o|x"]));

  // A key press would reach the follower's own input watch in this shared window; a fold cap
  // click outside `main` does not.
  fireEvent.click(leader.root.getAllByRole("button", { name: "Fold" })[0]!);
  await deliver();
  await waitFor(() =>
    expect(follower.root.queryByRole("group", { name: /^Detail of/ })).toBeNull(),
  );
  expect(follower.store.get(followTargetAtom)).toBe("bo");
});

const SENTENCE = "[data-sentence-id][data-focus]";

/**
 * Lays the reading column out in a 300px tall `main` that scrolls: sentence i starts 200px
 * further down than the one before it, and each of its characters is a 10px line.
 */
function layOut(main: HTMLElement) {
  let scrollTop = 0;
  Object.defineProperty(main, "scrollTop", {
    configurable: true,
    get: () => scrollTop,
    set: (value: number) => {
      scrollTop = value;
    },
  });
  const scrollTo = vi.fn(({ top = 0 }: ScrollToOptions) => (scrollTop = top));
  Object.defineProperty(main, "scrollTo", { configurable: true, value: scrollTo });
  const sentenceTop = (sentence: Element) =>
    50 + 200 * [...main.querySelectorAll(SENTENCE)].indexOf(sentence) - scrollTop;
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    if (this === main) return new DOMRect(0, 0, 800, 300);
    return this.matches(SENTENCE) ? new DOMRect(0, sentenceTop(this), 800, 160) : new DOMRect();
  });
  const createRange = document.createRange.bind(document);
  vi.spyOn(document, "createRange").mockImplementation(() => {
    const range = createRange();
    range.getBoundingClientRect = () => {
      const sentence = range.startContainer.parentElement?.closest(SENTENCE);
      if (!sentence) return new DOMRect();
      const before = createRange();
      before.setStart(sentence, 0);
      before.setEnd(range.startContainer, range.startOffset);
      return new DOMRect(0, sentenceTop(sentence) + 10 * before.toString().length, 8, 10);
    };
    return range;
  });
  return { scrollTo, scroll: (top: number) => (scrollTop = top) };
}

it("test_a_leader_scroll_in_the_concept_column_moves_the_follower", async () => {
  pages[OVERVIEW] = pageOf(OVERVIEW, [
    sent("a", "First sentence here."),
    sent("b", "Second sentence here."),
    sent("c", "Third sentence here."),
  ]);
  // One tab at a time: both reading columns would share this window's `main`.
  const leader = tab(OVERVIEW, "main");
  const feature = { type: "live_presence", feature: FEATURE } as const;
  act(() =>
    handlePresenceList(leader.store, {
      ...feature,
      event: "following",
      followers: [{ person: "ada", name: "Ada" }],
    }),
  );
  await leader.root.findByText(/Second sentence/);
  const page = layOut(leader.container.querySelector("main")!);
  leader.sendBinary.mockClear();
  // The second sentence's top is 30px above the fold: its fourth line is the first one showing.
  page.scroll(280);
  fireEvent.scroll(leader.container.querySelector("main")!);
  await waitFor(() => expect(leader.sendBinary).toHaveBeenCalled());
  const [frame] = leader.sendBinary.mock.calls.at(-1)!;
  const view = JSON.parse(new TextDecoder().decode(decodeFrame(frame)!.payload));
  expect(view.anchor).toEqual({ scope: expect.any(String), offset: 3 });
  cleanup();
  vi.restoreAllMocks();

  const follower = tab(OVERVIEW, "main");
  await follower.root.findByText(/Second sentence/);
  const mirrored = layOut(follower.container.querySelector("main")!);
  act(() => handlePresenceList(follower.store, { ...feature, event: "follow", target: "bo" }));
  follower.receiveBinary(relayed(frame));
  await waitFor(() =>
    expect(mirrored.scrollTo).toHaveBeenLastCalledWith({ top: 280, behavior: "instant" }),
  );
  expect(follower.store.get(followTargetAtom)).toBe("bo");
});
