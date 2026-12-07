import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { Link, MemoryRouter, useLocation } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import checklistFixture from "@/plan/api/fixtures/checklist.json";
import chatFixture from "@/plan/api/fixtures/chat-snapshot.json";
import hostedFixture from "@/plan/api/fixtures/server-info-hosted.json";
import { checklistViewSchema, serverInfoSchema } from "@/plan/api/schema";
import { chatSnapshotSchema } from "@/plan/api/schema-chat";
import { applyChatFrame, snapshotAtom } from "@/plan/chat/model";
import { roomSnapshotAtom } from "@/plan/chat/room-model";
import { bridgeSession, roomOf, roomTurn } from "@/plan/chat/room-test-kit";
import { storageKey } from "@/plan/chat/storage";
import { presentPeopleAtom } from "@/plan/members/presence";
import { planSocketAtom, projectAtom, serverInfoAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import {
  anchorsByFeatureAtom,
  followTargetAtom,
  handlePresenceList,
  sendPresence,
  shareMyPointerAtom,
  showOthersPointersAtom,
} from "./presence-atoms";
import { usePresenceSender } from "./presence-sender";

const TYPE = "live_presence";
const PATH = "product/alpha/section_04.md";
const overview = { kind: "page", label: "Product overview" } as const;
const entry = (away: boolean) => ({
  person: "ada",
  name: "Ada",
  role: "editor" as const,
  slot: 1,
  sharing: false,
  claude: false,
  colour: { hue: 207 },
  location: overview,
  away,
});

function Page() {
  const { pathname } = useLocation();
  usePresenceSender(pathname === "/" ? null : pathname.startsWith("/f/beta") ? "beta" : "alpha");
  return (
    <>
      <main>
        <Link to="/f/alpha/product/section_04">Summary</Link>
        <Link to={`/files/${PATH}`}>File</Link>
        <Link to="/f/beta/product">Beta</Link>
        <Link to="/">Home</Link>
      </main>
      <aside className="chat-panel">
        <h2 data-chat-heading title="Draft section 04">
          Draft section 04
        </h2>
        <button type="button">Chat transcript</button>
      </aside>
    </>
  );
}

function setup(hosted = true) {
  const store = createStore();
  store.set(
    serverInfoAtom,
    serverInfoSchema.parse({ ...hostedFixture, hosted: hosted ? hostedFixture.hosted : undefined }),
  );
  const checklist = checklistViewSchema.parse({
    ...checklistFixture.checklists[0],
    feature: "alpha",
    sections: [{ number: "04", name: "Example", written: true, open_questions: 0 }],
  });
  store.set(projectAtom, { checklists: [checklist], standalone: [], moves: [] });
  const fake = fakePlanSocket();
  store.set(planSocketAtom, fake.socket);
  const view = render(
    <Provider store={store}>
      <MemoryRouter initialEntries={["/f/alpha/product"]}>
        <Page />
      </MemoryRouter>
    </Provider>,
  );
  return { ...fake, ...view, store };
}

afterEach(() => {
  cleanup();
  localStorage.clear();
  vi.restoreAllMocks();
});

it("test_sender_tracks_location_editing_chat_and_departure", async () => {
  const { sent, store } = setup();
  expect(sent[0]).toMatchObject({ command: "here", location: overview });
  fireEvent.click(screen.getByText("Summary"));
  expect(sent.at(-1)).toMatchObject({
    command: "here",
    location: { kind: "document", path: PATH, summary: true, editing: false },
  });
  fireEvent.click(screen.getByText("File"));
  expect(sent.at(-1)).toMatchObject({
    command: "here",
    location: { kind: "document", path: PATH, editing: false },
  });
  const editor = document.createElement("div");
  editor.setAttribute("data-edit-mode", "");
  screen.getByRole("main").append(editor);
  await waitFor(() =>
    expect(sent.at(-1)).toMatchObject({
      command: "here",
      location: { kind: "document", path: PATH, editing: true },
    }),
  );
  const snapshot = chatSnapshotSchema.parse(chatFixture);
  if (!snapshot.session) throw new Error("Expected a chat session in the fixture");
  const chat = { ...snapshot.session, feature: "alpha", state: "idle" } as const;
  act(() => store.set(snapshotAtom, { ...snapshot, session: chat }));
  fireEvent.focusIn(screen.getByRole("button", { name: "Chat transcript" }));
  expect(sent.at(-1)).toMatchObject({
    command: "here",
    location: {
      kind: "document",
      path: PATH,
      editing: true,
      chat: { id: chat.id, name: "Draft section 04" },
    },
  });
  act(() =>
    handlePresenceList(store, {
      type: TYPE,
      event: "presence_list",
      feature: "alpha",
      entries: [entry(false)],
    }),
  );
  expect(store.get(presentPeopleAtom)).toEqual(new Set(["ada"]));
  fireEvent.click(screen.getByText("Home"));
  expect(sent.at(-1)).toEqual({ type: TYPE, command: "leave" });
  expect(store.get(presentPeopleAtom).size).toBe(0);
});

it("test_feature_switch_sends_no_leave_between_the_two_here_commands", () => {
  const { sent } = setup();
  expect(sent[0]).toMatchObject({ command: "here", feature: "alpha" });
  const before = sent.length;
  fireEvent.click(screen.getByText("Beta"));
  const after = sent.slice(before);
  const commands = after.flatMap((frame) => ("command" in frame ? [frame] : []));
  expect(commands.find((frame) => frame.command === "here")).toMatchObject({ feature: "beta" });
  expect(commands.filter((frame) => frame.command === "leave")).toEqual([]);
  fireEvent.click(screen.getByText("Home"));
  expect(sent.at(-1)).toEqual({ type: TYPE, command: "leave" });
});

it("test_sender_reports_the_chat_alone_only_when_no_document_is_shown", () => {
  const { sent, store } = setup();
  const snapshot = chatSnapshotSchema.parse(chatFixture);
  if (!snapshot.session) throw new Error("Expected a chat session in the fixture");
  const chat = { ...snapshot.session, feature: "alpha", state: "idle" } as const;
  act(() => store.set(snapshotAtom, { ...snapshot, session: chat }));
  fireEvent.focusIn(screen.getByRole("button", { name: "Chat transcript" }));
  expect(sent.at(-1)).toMatchObject({
    command: "here",
    location: { kind: "chat", id: chat.id, name: "Draft section 04" },
  });
  fireEvent.click(screen.getByText("Summary"));
  fireEvent.focusIn(screen.getByRole("button", { name: "Chat transcript" }));
  expect(sent.at(-1)).toMatchObject({
    command: "here",
    location: { kind: "document", path: PATH, summary: true, chat: { id: chat.id } },
  });
});

it("test_sender_reports_the_room_not_the_bridge_session_it_runs_on", () => {
  const { sent, store } = setup();
  act(() => {
    store.set(roomSnapshotAtom, roomOf("room-1", "alpha"));
    applyChatFrame(
      store,
      roomTurn("room-1", { op: "session", session: bridgeSession("bridge-1") }),
    );
  });
  fireEvent.focusIn(screen.getByRole("button", { name: "Chat transcript" }));
  expect(sent.at(-1)).toMatchObject({
    command: "here",
    location: { kind: "chat", id: "room-1" },
  });
});

it("test_sender_throttles_input_until_away_and_reports_visibility", () => {
  let hidden = false;
  vi.spyOn(document, "hidden", "get").mockImplementation(() => hidden);
  const { sent, store } = setup();
  fireEvent.click(screen.getByText("Summary"));
  expect(sent.at(-1)).toMatchObject({ command: "here", hidden: false, input: false });
  const inputs = () => sent.filter((frame) => "input" in frame && frame.input);
  fireEvent.keyDown(window, { key: "a" });
  fireEvent.keyDown(window, { key: "b" });
  expect(inputs()).toHaveLength(1);
  act(() =>
    handlePresenceList(store, {
      type: TYPE,
      event: "presence_list",
      feature: "alpha",
      entries: [entry(true)],
    }),
  );
  fireEvent.keyDown(window, { key: "c" });
  fireEvent.keyDown(window, { key: "d" });
  expect(inputs()).toHaveLength(2);
  hidden = true;
  fireEvent(document, new Event("visibilitychange"));
  expect(sent.at(-1)).toMatchObject({ command: "here", hidden: true, input: false });
});

it.each(["focus", "visibilitychange"])("reports input immediately on %s", (event) => {
  let hidden = false;
  vi.spyOn(document, "hidden", "get").mockImplementation(() => hidden);
  // A window without focus joins without claiming input.
  vi.spyOn(document, "hasFocus").mockReturnValue(false);
  const { sent, unmount } = setup();
  fireEvent.keyDown(window, { key: "a" });
  expect(sent.at(-1)).toMatchObject({ command: "here", input: true });

  if (event === "visibilitychange") {
    hidden = true;
    fireEvent(document, new Event(event));
    hidden = false;
  }
  const target = event === "focus" ? window : document;
  const before = sent.length;
  fireEvent(target, new Event(event));
  expect(sent.slice(before)).toEqual([
    {
      type: TYPE,
      command: "here",
      feature: "alpha",
      location: overview,
      hidden: false,
      input: true,
    },
  ]);
  fireEvent.keyDown(window, { key: "b" });
  expect(sent).toHaveLength(before + 1);

  unmount();
  const after = sent.length;
  fireEvent(target, new Event(event));
  expect(sent).toHaveLength(after);
});

it("test_sender_replays_preferences_and_follow_after_clearing_reconnected_anchors", () => {
  const { sent, store, resync, unmount } = setup();
  act(() => store.set(shareMyPointerAtom, false));
  expect(sent.at(-1)).toEqual({ type: TYPE, command: "share_pointer", on: false });
  store.set(followTargetAtom, "p-bo");
  store.set(anchorsByFeatureAtom, new Map([["alpha", new Map([[2, "doc:a"]])]]));
  resync();
  expect(store.get(anchorsByFeatureAtom).size).toBe(0);
  // The focused window rejoins as the tab in use, so an idle tab rejoining after it keeps no view.
  expect(sent.slice(-3)).toEqual([
    {
      type: TYPE,
      command: "here",
      feature: "alpha",
      location: overview,
      hidden: false,
      input: true,
    },
    { type: TYPE, command: "share_pointer", on: false },
    { type: TYPE, command: "follow", target: "p-bo" },
  ]);
  unmount();
  expect(sent.at(-1)).toEqual({ type: TYPE, command: "leave" });
});

it("test_input_after_the_window_lost_focus_claims_the_tab_at_once", () => {
  const focused = vi.spyOn(document, "hasFocus").mockReturnValue(false);
  const { sent, resync } = setup();
  const inputs = () => sent.filter((frame) => "input" in frame && frame.input).length;
  expect(inputs()).toBe(0);
  resync();
  expect(inputs()).toBe(0);

  fireEvent.keyDown(window, { key: "a" });
  expect(inputs()).toBe(1);
  fireEvent.wheel(window);
  expect(inputs()).toBe(1);
  // Another window takes focus; a wheel over this one, beside it, is this tab in use again.
  fireEvent.blur(window);
  fireEvent.pointerMove(window);
  expect(inputs()).toBe(1);
  fireEvent.wheel(window);
  expect(inputs()).toBe(2);
  fireEvent.wheel(window);
  expect(inputs()).toBe(2);

  focused.mockReturnValue(true);
  resync();
  expect(inputs()).toBe(3);
});

it("test_pointer_preferences_persist_in_the_browser", () => {
  const { sent, store } = setup();
  const project = hostedFixture.project_key;
  expect(store.get(shareMyPointerAtom)).toBe(true);
  expect(store.get(showOthersPointersAtom)).toBe(true);
  const initial = sent.length;
  act(() => store.set(showOthersPointersAtom, false));
  expect(sent).toHaveLength(initial);
  act(() => store.set(shareMyPointerAtom, false));
  expect(localStorage.getItem(storageKey(project, "show-others-pointers"))).toBe("false");
  expect(localStorage.getItem(storageKey(project, "share-my-pointer"))).toBe("false");
});

it("test_sender_is_inert_in_solo_mode", () => {
  const { sent, store, resync, unmount } = setup(false);
  expect(sendPresence(store, { type: TYPE, command: "leave" })).toBe(false);
  fireEvent.keyDown(window, { key: "a" });
  resync();
  unmount();
  expect(sent).toEqual([]);
});
