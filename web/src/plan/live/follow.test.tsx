import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { Link, MemoryRouter, useLocation } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import chatFixture from "@/plan/api/fixtures/chat-snapshot.json";
import overviewFixture from "@/plan/api/fixtures/concept-overview.json";
import hostedFixture from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { chatSnapshotSchema } from "@/plan/api/schema-chat";
import { conceptPageSchema } from "@/plan/api/schema-concept";
import { applyChatFrame, snapshotAtom } from "@/plan/chat/model";
import { roomListsAtom, roomSnapshotAtom, selectRoomAtom } from "@/plan/chat/room-model";
import { bridgeSession, roomOf, roomTurn } from "@/plan/chat/room-test-kit";
import { screenAtom } from "@/plan/chat/screen";
import { ScreenSync } from "@/plan/chat/screen-sync";
import { panelSessionAtom } from "@/plan/chat/session-home";
import { chatSheetOpenAtom } from "@/plan/chat/sheet-state";
import { conceptPageAtom } from "@/plan/concept/page-state";
import { openRunsAtom } from "@/plan/concept/view-state";
import { planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { FollowController } from "./follow";
import { decodeFrame, encodeFrame, FrameKind } from "./frames";
import type { FollowView } from "./follow-wire";
import { hueColour } from "./hue";
import { followTargetAtom, handlePresenceList, presenceRouteFeatureAtom } from "./presence-atoms";

const FEATURE = "alpha";
const START = "/f/alpha/product";
const FILE = "/f/alpha/source/product/alpha/index.md";

function Page() {
  const { pathname, search } = useLocation();
  return (
    <main>
      <Link to="/f/beta">Open another place</Link>
      <div data-doc-container>
        <p className="md" data-src="4">
          Document text
        </p>
      </div>
      <div role="region" aria-label="Route">
        {pathname}
        {search}
      </div>
    </main>
  );
}

function setup() {
  const store = createStore();
  const fake = fakePlanSocket();
  store.set(serverInfoAtom, serverInfoSchema.parse(hostedFixture));
  store.set(planSocketAtom, fake.socket);
  store.set(presenceRouteFeatureAtom, FEATURE);
  handlePresenceList(store, {
    type: "live_presence",
    event: "presence_list",
    feature: FEATURE,
    entries: ["Bo", "Cy"].map((name, index) => ({
      person: name.toLowerCase(),
      name,
      slot: index + 10,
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
      <MemoryRouter initialEntries={[START]}>
        <FollowController feature={FEATURE} />
        <Page />
      </MemoryRouter>
    </Provider>,
  );
  function follow(target: string | null = "bo") {
    act(() =>
      handlePresenceList(store, {
        type: "live_presence",
        event: "follow",
        feature: FEATURE,
        target,
      }),
    );
  }
  function viewers(count: number) {
    act(() =>
      handlePresenceList(store, {
        type: "live_presence",
        event: "following",
        feature: FEATURE,
        followers: Array.from({ length: count }, (_, i) => ({ person: `p-${i}`, name: "" })),
      }),
    );
  }
  return { ...fake, store, follow, viewers };
}

function relay(route = FILE, slot = 10, patch: Partial<FollowView> = {}) {
  const bytes = new TextEncoder().encode(
    JSON.stringify({
      route,
      mode: "file",
      chat: null,
      editor: false,
      anchor: null,
      ...patch,
    }),
  );
  const payload = new Uint8Array(2 + bytes.length);
  new DataView(payload.buffer).setUint16(0, slot, true);
  payload.set(bytes, 2);
  return new Uint8Array(encodeFrame(FrameKind.View, 0, payload)).buffer;
}

function dragScrollbar() {
  const main = document.querySelector("main")!;
  Object.defineProperties(main, {
    offsetWidth: { value: 100 },
    clientWidth: { value: 84 },
    scrollHeight: { value: 400 },
    clientHeight: { value: 100 },
  });
  vi.spyOn(main, "getBoundingClientRect").mockReturnValue(new DOMRect(0, 0, 100, 100));
  fireEvent(main, new MouseEvent("pointerdown", { bubbles: true, clientX: 95, clientY: 40 }));
}

function route() {
  return screen.getByLabelText("Route").textContent;
}

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
  localStorage.clear();
  sessionStorage.clear();
});

it.each([
  ["Stop", () => fireEvent.click(screen.getByRole("button", { name: "Stop" }))],
  ["Escape", () => fireEvent.keyDown(document.body, { key: "Escape" })],
  ["wheel", () => fireEvent.wheel(screen.getByText("Document text"))],
  ["touch scroll", () => fireEvent.touchMove(screen.getByText("Document text"))],
  ["scroll key", () => fireEvent.keyDown(document.body, { key: "PageDown" })],
  ["scrollbar drag", dragScrollbar],
  ["text click", () => fireEvent.click(screen.getByText("Document text"))],
  ["typing", () => fireEvent.keyDown(document.body, { key: "a" })],
  [
    "opening another place",
    () => fireEvent.click(screen.getByRole("link", { name: "Open another place" })),
  ],
] as const)("test_stops_following_on_%s", async (_reason, trigger) => {
  const { store, follow, sent } = setup();
  follow();
  expect(screen.getByRole("status", { name: "" }).textContent).toBe("Following Bo");
  expect(screen.getByRole("button", { name: "Stop" }).tabIndex).toBe(0);
  trigger();
  await waitFor(() => expect(store.get(followTargetAtom)).toBeNull());
  expect(sent).toEqual([{ type: "live_presence", command: "follow", target: null }]);
  expect(screen.queryByRole("button", { name: "Stop" })).toBeNull();
});

it("test_follow_banner_takes_the_followed_persons_colour", () => {
  const { follow } = setup();
  follow("cy");
  const banner = document.querySelector<HTMLElement>(".live-follow");
  // Cy carries hue 80 in the presence list; the follower, Ada, is not in it.
  expect(banner?.style.getPropertyValue("--follow-colour")).toBe(hueColour({ hue: 80 }));
});

it("test_applies_target_route_and_programmatic_scroll_keeps_following", async () => {
  const { store, follow, receiveBinary, sent } = setup();
  const main = document.querySelector("main")!;
  const scrollTo = vi.fn(() => fireEvent.scroll(main));
  Object.defineProperty(main, "scrollTo", { value: scrollTo });
  follow();
  receiveBinary(relay());
  await waitFor(() => expect(route()).toBe(FILE));
  await waitFor(() => expect(scrollTo).toHaveBeenCalledWith({ top: 0, behavior: "instant" }));
  expect(store.get(followTargetAtom)).toBe("bo");
  expect(sent).toEqual([]);
});

it("test_stops_on_server_clear_and_closes_the_mirrored_editor", async () => {
  const { store, follow, receiveBinary, sent } = setup();
  follow();
  receiveBinary(relay(FILE, 10, { editor: true }));
  await waitFor(() => expect(route()).toBe(FILE + "?edit=1"));
  follow(null);
  await waitFor(() => expect(route()).toBe(FILE));
  expect(store.get(followTargetAtom)).toBeNull();
  expect(screen.queryByRole("button", { name: "Stop" })).toBeNull();
  expect(sent).toEqual([]);
});

it("test_ignores_records_from_people_other_than_the_target", () => {
  const { follow, receiveBinary } = setup();
  follow();
  receiveBinary(relay(FILE, 11));
  receiveBinary(relay(FILE, 999));
  expect(route()).toBe(START);
});

it.each([
  "https://evil.example/f/alpha",
  "javascript:alert(1)",
  "//evil.example/f/alpha",
  "/\\evil.example/f/alpha",
  "/f/alpha/%2e%2e/beta",
  "/f/alpha/source/%2f%2fevil.example",
  "/f/alpha/source/a%00.md",
  "/f/alpha/source/a%7f.md",
  FILE + "?tab=a\u0009b",
  "/f/beta/product",
  FILE + "?edit=1",
])("test_rejects_bad_route_%s", (bad) => {
  const { follow, receiveBinary } = setup();
  follow();
  receiveBinary(relay(bad));
  expect(route()).toBe(START);
});

it("test_publishes_changes_only_while_visible_and_followed_at_eight_hz", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "performance"] });
  const visibility = vi.spyOn(document, "hidden", "get").mockReturnValue(false);
  const { viewers, sendBinary } = setup();
  expect(sendBinary).not.toHaveBeenCalled();

  viewers(1);
  expect(sendBinary).toHaveBeenCalledTimes(1);
  const [first] = sendBinary.mock.calls[0]!;
  const frame = decodeFrame(first);
  expect(frame).toMatchObject({ kind: FrameKind.View, channel: 0 });
  expect(JSON.parse(new TextDecoder().decode(frame?.payload))).toMatchObject({
    route: START,
    mode: "concept",
  });

  fireEvent.click(screen.getByRole("link", { name: "Open another place" }));
  await act(async () => {});
  expect(sendBinary).toHaveBeenCalledTimes(1);
  act(() => vi.advanceTimersByTime(125));
  expect(sendBinary).toHaveBeenCalledTimes(2);
  fireEvent.scroll(document.querySelector("main")!);
  act(() => vi.advanceTimersByTime(125));
  expect(sendBinary).toHaveBeenCalledTimes(2);

  visibility.mockReturnValue(true);
  fireEvent(document, new Event("visibilitychange"));
  viewers(2);
  act(() => vi.advanceTimersByTime(250));
  expect(sendBinary).toHaveBeenCalledTimes(2);
  visibility.mockReturnValue(false);
  fireEvent(document, new Event("visibilitychange"));
  expect(sendBinary).toHaveBeenCalledTimes(3);
  viewers(0);
  fireEvent.scroll(document.querySelector("main")!);
  act(() => vi.advanceTimersByTime(250));
  expect(sendBinary).toHaveBeenCalledTimes(3);
});

it("test_a_page_read_that_keeps_failing_is_logged_once_and_the_next_change_retries", () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "performance"] });
  vi.spyOn(document, "hidden", "get").mockReturnValue(false);
  const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
  const query = document.querySelector.bind(document);
  let lookups = 0;
  const reading = vi.spyOn(document, "querySelector").mockImplementation((selector: string) => {
    // The first editor lookup is the publisher's setup; every one after it is a view read.
    if (selector.startsWith("main ") && lookups++ > 0) throw new Error("selection moved");
    return query(selector);
  });
  const { viewers, sendBinary } = setup();
  viewers(1);
  fireEvent.scroll(document.querySelector("main")!);
  act(() => vi.advanceTimersByTime(250));
  fireEvent.scroll(document.querySelector("main")!);
  act(() => vi.advanceTimersByTime(250));
  expect(sendBinary).not.toHaveBeenCalled();
  expect(warn).toHaveBeenCalledTimes(1);
  expect(warn.mock.calls[0]![0]).toContain("follow view");
  reading.mockImplementation(query);
  fireEvent.scroll(document.querySelector("main")!);
  act(() => vi.advanceTimersByTime(250));
  expect(sendBinary).toHaveBeenCalledTimes(1);
});

it("test_applies_scroll_from_a_document_source_offset", async () => {
  const { follow, receiveBinary } = setup();
  const main = document.querySelector("main")!;
  const scrollTo = vi.fn();
  Object.defineProperty(main, "scrollTo", { value: scrollTo });
  const createRange = document.createRange.bind(document);
  const measure = vi.fn((range: Range) => new DOMRect(0, range.startOffset * 20, 1, 16));
  vi.spyOn(document, "createRange").mockImplementation(() => {
    const range = createRange();
    range.getBoundingClientRect = () => measure(range);
    return range;
  });
  follow();
  receiveBinary(relay(FILE, 10, { anchor: { scope: null, offset: 6 } }));
  await waitFor(() => expect(scrollTo).toHaveBeenCalledWith({ top: 40, behavior: "instant" }));
  expect(measure.mock.calls[0]?.[0].startContainer.textContent).toBe("Document text");
});

it("test_opens_and_folds_the_target_concept_sites", () => {
  const { store, follow, receiveBinary } = setup();
  const key = "overview/alpha/product";
  const page = conceptPageSchema.parse({
    ...overviewFixture,
    feature: FEATURE,
    key,
    key_chips: [],
    blocks: [
      {
        kind: "paragraph",
        sentences: [
          {
            id: "s1",
            text: "First sentence.",
            marks: [],
            plans: [],
            citations: [{ kind: "source", path: "doc/product/alpha/index.md", anchor: "first" }],
            rests_on: [{ path: "doc/product/alpha/index.md", anchor: "first" }],
          },
        ],
      },
    ],
  });
  act(() => store.set(conceptPageAtom(key), { page, previous: null, error: null }));
  follow();
  receiveBinary(relay(START, 10, { mode: "concept", open: [["s1", null]] }));
  expect(store.get(openRunsAtom(key))).toMatchObject([{ sentenceId: "s1", parent: null }]);
  receiveBinary(relay(START, 10, { mode: "concept", open: [] }));
  expect(store.get(openRunsAtom(key))).toEqual([]);
});

it("test_mirrors_the_available_chat_without_stopping_follow", () => {
  const { store, follow, receiveBinary } = setup();
  const chat = chatSnapshotSchema.parse(chatFixture);
  act(() => store.set(snapshotAtom, chat));
  follow();
  receiveBinary(relay(START, 10, { mode: "concept", chat: chat.session!.id }));
  expect(store.get(chatSheetOpenAtom)).toBe(true);
  receiveBinary(relay(START, 10, { mode: "concept", chat: null }));
  expect(store.get(chatSheetOpenAtom)).toBe(false);
  expect(store.get(followTargetAtom)).toBe("bo");
});

const ROOM = "room-1";

function listRooms(store: ReturnType<typeof setup>["store"], feature: string, ...ids: string[]) {
  act(() =>
    store.set(roomListsAtom, new Map([[feature, ids.map((id) => roomOf(id, feature).chat)]])),
  );
}

function seatRoom(store: ReturnType<typeof setup>["store"]) {
  act(() => {
    store.set(screenAtom, { feature: FEATURE, plan: null });
    store.set(roomSnapshotAtom, roomOf(ROOM, FEATURE));
    store.set(chatSheetOpenAtom, true);
  });
}

it("test_hosted_publisher_names_the_room_after_its_session_starts", async () => {
  const { store, viewers, sendBinary } = setup();
  seatRoom(store);
  viewers(1);
  expect(sendBinary).toHaveBeenCalledTimes(1);
  act(() =>
    applyChatFrame(store, roomTurn(ROOM, { op: "session", session: bridgeSession("bridge-1") })),
  );
  // The panel's session is now the bridge session; a person following this tab needs the room.
  expect(store.get(panelSessionAtom)?.id).toBe("bridge-1");
  // Let the publisher's 125ms throttle pass: a view naming the bridge session would be sent now.
  await act(() => new Promise((resolve) => setTimeout(resolve, 200)));
  const chats = sendBinary.mock.calls.map(([bytes]) => {
    const payload = decodeFrame(bytes)?.payload;
    return (JSON.parse(new TextDecoder().decode(payload)) as FollowView).chat;
  });
  expect(new Set(chats)).toEqual(new Set([ROOM]));
});

it("test_hosted_follower_is_taken_into_the_followed_room", () => {
  const { store, follow, receiveBinary } = setup();
  act(() => store.set(screenAtom, { feature: FEATURE, plan: null }));
  listRooms(store, FEATURE, ROOM);
  follow();
  receiveBinary(relay(START, 10, { mode: "concept", chat: ROOM }));
  expect(store.get(selectRoomAtom)).toBe(ROOM);
  expect(store.get(chatSheetOpenAtom)).toBe(true);
  receiveBinary(relay(START, 10, { mode: "concept", chat: null }));
  expect(store.get(selectRoomAtom)).toBeNull();
  expect(store.get(chatSheetOpenAtom)).toBe(false);
  expect(store.get(followTargetAtom)).toBe("bo");
});

it("test_hosted_follower_never_selects_a_chat_that_is_no_room", () => {
  const { store, follow, receiveBinary } = setup();
  act(() => store.set(screenAtom, { feature: FEATURE, plan: null }));
  listRooms(store, FEATURE, ROOM);
  follow();
  // The leader has a kickoff or a solo session open: its id names no room of the feature.
  receiveBinary(relay(START, 10, { mode: "concept", chat: "kickoff-1" }));
  expect(store.get(selectRoomAtom)).toBeNull();
  expect(store.get(chatSheetOpenAtom)).toBe(false);
  expect(store.get(followTargetAtom)).toBe("bo");
});

it("test_hosted_follower_takes_the_followed_room_once_the_list_holds_it", () => {
  const { store, follow, receiveBinary } = setup();
  act(() => store.set(screenAtom, { feature: FEATURE, plan: null }));
  follow();
  receiveBinary(relay(START, 10, { mode: "concept", chat: ROOM }));
  expect(store.get(selectRoomAtom)).toBeNull();
  listRooms(store, FEATURE, ROOM);
  expect(store.get(selectRoomAtom)).toBe(ROOM);
  expect(store.get(chatSheetOpenAtom)).toBe(true);
});

it("test_hosted_follower_who_picks_another_room_ends_the_follow_and_keeps_it", () => {
  const { store, follow, receiveBinary, sent } = setup();
  act(() => store.set(screenAtom, { feature: FEATURE, plan: null }));
  listRooms(store, FEATURE, ROOM);
  const list = document.body.appendChild(document.createElement("div"));
  list.className = "chat-room-list";
  const row = list.appendChild(document.createElement("button"));
  row.addEventListener("click", () => store.set(selectRoomAtom, "other-room"));
  follow();
  receiveBinary(relay(START, 10, { mode: "concept", chat: ROOM }));
  expect(store.get(selectRoomAtom)).toBe(ROOM);

  act(() => {
    fireEvent.click(row);
  });
  expect(store.get(followTargetAtom)).toBeNull();
  expect(sent).toEqual([{ type: "live_presence", command: "follow", target: null }]);
  expect(store.get(selectRoomAtom)).toBe("other-room");
  expect(store.get(chatSheetOpenAtom)).toBe(true);
  list.remove();
});

function RoutedFollower() {
  const { pathname } = useLocation();
  const feature = /^\/f\/([^/]+)/.exec(pathname)?.[1] ?? null;
  return (
    <>
      <ScreenSync />
      <FollowController feature={feature} />
    </>
  );
}

it("test_hosted_follower_who_trails_a_person_into_another_feature_lands_in_their_room", async () => {
  const store = createStore();
  const fake = fakePlanSocket();
  store.set(serverInfoAtom, serverInfoSchema.parse(hostedFixture));
  store.set(planSocketAtom, fake.socket);
  store.set(presenceRouteFeatureAtom, FEATURE);
  render(
    <Provider store={store}>
      <MemoryRouter initialEntries={[START]}>
        <RoutedFollower />
        <Page />
      </MemoryRouter>
    </Provider>,
  );
  // The follower sits in an alpha room while the person they follow moves to beta's room.
  act(() => store.set(roomSnapshotAtom, roomOf("alpha-room", FEATURE)));
  const bo = {
    person: "bo",
    name: "Bo",
    slot: 10,
    role: "editor" as const,
    sharing: false,
    claude: false,
    colour: { hue: 40 },
    away: false,
    location: { kind: "page", label: "Product overview" } as const,
  };
  const frame = (feature: string) => ({ type: "live_presence" as const, feature });
  act(() => {
    handlePresenceList(store, { ...frame(FEATURE), event: "presence_list", entries: [bo] });
    handlePresenceList(store, { ...frame(FEATURE), event: "follow", target: "bo" });
    handlePresenceList(store, {
      ...frame(FEATURE),
      event: "follow_moved",
      target: "bo",
      to_feature: "beta",
    });
  });
  await waitFor(() => expect(route()).toMatch(/^\/f\/beta(\/|$)/));
  act(() => {
    store.set(presenceRouteFeatureAtom, "beta");
    handlePresenceList(store, { ...frame("beta"), event: "presence_list", entries: [bo] });
    handlePresenceList(store, { ...frame("beta"), event: "follow", target: "bo" });
  });
  act(() => store.set(roomListsAtom, new Map([["beta", [roomOf("beta-room", "beta").chat]]])));
  fake.receiveBinary(relay("/f/beta/product", 10, { mode: "concept", chat: "beta-room" }));
  await waitFor(() => expect(store.get(selectRoomAtom)).toBe("beta-room"));
  expect(store.get(chatSheetOpenAtom)).toBe(true);
  expect(store.get(followTargetAtom)).toBe("bo");
});

it.each([
  ["a chat row", '<div class="chat-room-list"><button type="button" id="own">Row</button></div>'],
  ["a text field", '<input id="own" />'],
  ["a text area", '<textarea id="own"></textarea>'],
  ["a menu item", '<div role="menu"><button role="menuitem" id="own">Item</button></div>'],
  ["a list box option", '<div role="listbox"><div role="option" id="own">One</div></div>'],
  ["a dialog", '<div role="dialog"><button type="button" id="own">Close</button></div>'],
])("test_moving_focus_with_arrow_keys_in_%s_keeps_the_follow", (_where, html) => {
  const { store, follow } = setup();
  follow();
  document.body.insertAdjacentHTML("beforeend", html);
  const own = document.getElementById("own")!;
  for (const key of ["ArrowUp", "ArrowDown", "Home", "End", "PageDown"]) {
    fireEvent.keyDown(own, { key });
  }
  expect(store.get(followTargetAtom)).toBe("bo");
  own.remove();
  fireEvent.keyDown(document.body, { key: "ArrowDown" });
  expect(store.get(followTargetAtom)).toBeNull();
});

it("test_typing_in_a_text_field_still_ends_the_follow", () => {
  const { store, follow } = setup();
  follow();
  document.body.insertAdjacentHTML("beforeend", '<input id="own" />');
  fireEvent.keyDown(document.getElementById("own")!, { key: "a" });
  expect(store.get(followTargetAtom)).toBeNull();
});

function dropRoster(store: ReturnType<typeof createStore>) {
  act(() =>
    handlePresenceList(store, {
      type: "live_presence",
      event: "presence_list",
      feature: FEATURE,
      entries: [],
    }),
  );
}

it("test_the_banner_keeps_the_followed_persons_name_when_their_roster_row_goes", () => {
  const { store, follow } = setup();
  follow("bo");
  expect(screen.getByRole("status", { name: "" }).textContent).toBe("Following Bo");
  dropRoster(store);
  expect(store.get(followTargetAtom)).toBe("bo");
  expect(screen.getByRole("status", { name: "" }).textContent).toBe("Following Bo");
});

it("test_the_banner_never_shows_a_person_id_for_someone_the_roster_never_held", () => {
  const { store, follow } = setup();
  follow("nick:9f3a");
  expect(screen.getByRole("status", { name: "" }).textContent).toBe("Following Unnamed");
  dropRoster(store);
  expect(screen.getByRole("status", { name: "" }).textContent).toBe("Following Unnamed");
});
