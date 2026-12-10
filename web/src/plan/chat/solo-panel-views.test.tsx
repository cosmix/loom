// Which view a feature's panel shows on a solo planner (roomViewAtom), and who the reader is there.
import { act, cleanup, render, screen } from "@testing-library/react";
import { Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { beforeAll, expect, it } from "vitest";

import fixture from "@/plan/api/fixtures/chat-snapshot.json";
import hello from "@/plan/api/fixtures/hello.json";
import { checklistViewSchema } from "@/plan/api/schema";
import { chatSnapshotSchema, type ChatFrame, type SessionState } from "@/plan/api/schema-chat";
import type { ChatRow } from "@/plan/api/schema-rooms";
import { planSocketAtom, projectAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";
import { applyChatFrame } from "./model";
import { ChatPanel, ChatRegistrations } from "./panel";
import { installPanelLifecycle, storeFor } from "./panel-test-kit";
import { readerIdAtom, roomAudienceAtom } from "./room-audience";
import { roomViewAtom } from "./room-panel-state";
import { screenAtom } from "./screen";
import { sessionSnapshotFrame } from "./session-frames-kit";
import { wroteTurns } from "./start-chat-test-kit";

// Cached before the tests run so the lazy boundary resolves on the next microtask.
beforeAll(async () => {
  await import("./room-content");
});

installPanelLifecycle();

type Store = ReturnType<typeof storeFor>;

const FEATURE = "alpha";
const AT = "2026-12-03T09:00:00Z";
const LOCAL = { id: "local", display_name: "Ada" };

function chatRow(id: string, state: ChatRow["state"]): ChatRow {
  const ended = state === "ended";
  return {
    id,
    feature: FEATURE,
    name: `Chat ${id}`,
    offer: null,
    state,
    people: [LOCAL],
    started_by: LOCAL,
    started_at: AT,
    last_message_at: AT,
    last_message: null,
    ended_by: ended ? LOCAL : null,
    ended_at: ended ? AT : null,
  };
}

const OPEN = chatRow("open", "idle");
const ENDED = chatRow("ended", "ended");

/** A solo planner: no hosted view and a reader with no person. */
function soloStore(): Store {
  const store = storeFor();
  store.set(serverInfoAtom, { ...store.get(serverInfoAtom)!, hosted: undefined, read_only: [] });
  store.set(youAtom, { ...hello.you, person: null });
  const checklists = hello.checklists.map((item) => checklistViewSchema.parse(item));
  const features = checklists.map((checklist) => ({ ...checklist, feature: FEATURE }));
  store.set(projectAtom, { checklists: features, standalone: [], moves: [] });
  return store;
}

function hostedStore(): Store {
  const store = soloStore();
  const hosted = { open: false, may_create: false, needs_nickname: false, email_identifies: true };
  store.set(serverInfoAtom, { ...store.get(serverInfoAtom)!, hosted });
  return store;
}

const play = (store: Store, frame: unknown) => act(() => applyChatFrame(store, frame as ChatFrame));
const listOf = (store: Store, chats: ChatRow[]) =>
  play(store, { frame: "room", room: "list", feature: FEATURE, chats });

/** The session that is no room of this feature: a pressure step, a kickoff. */
function ownSession(state: SessionState) {
  const parsed = chatSnapshotSchema.parse(fixture);
  const session = { ...parsed.session!, state, feature: FEATURE, plan: null };
  return sessionSnapshotFrame({ session, turns: wroteTurns, queue: [], previous: null });
}

function expectSessionView(store: Store): void {
  expect(store.get(roomViewAtom)).toBe("session");
  expect(screen.getByRole("log").textContent).toContain("Hi");
  expect(screen.queryByRole("list", { name: "Feature chats" })).toBeNull();
  expect(screen.queryByRole("heading", { name: "New chat" })).toBeNull();
}

it("a solo screen shows its session before the list", async () => {
  for (const state of ["working", "ended"] as const) {
    const store = soloStore();
    store.set(planSocketAtom, fakePlanSocket().socket);
    render(
      <Provider store={store}>
        <MemoryRouter initialEntries={[`/f/${FEATURE}`]}>
          <ChatRegistrations />
          <ChatPanel />
        </MemoryRouter>
      </Provider>,
    );
    play(store, ownSession(state));
    expect(await screen.findByRole("log")).toBeTruthy();
    expectSessionView(store);
    listOf(store, [OPEN]);
    expectSessionView(store);
    listOf(store, [ENDED]);
    expectSessionView(store);
    cleanup();
  }
});

/** The default view of the feature's screen with no session, as the list frames arrive. */
function viewsOf(store: Store) {
  store.set(screenAtom, { feature: FEATURE, plan: null });
  const view = () => store.get(roomViewAtom);
  const after = (chats: ChatRow[]) => {
    listOf(store, chats);
    return view();
  };
  return { view, after };
}

it("a solo feature's default view follows its list; a hosted one stays on the list", () => {
  const solo = viewsOf(soloStore());
  expect(solo.view()).toBe("list");
  expect(solo.after([])).toBe("new");
  expect(solo.after([OPEN, ENDED])).toBe("list");
  expect(solo.after([ENDED])).toBe("new");

  const hosted = viewsOf(hostedStore());
  expect(hosted.after([ENDED])).toBe("list");
  expect(hosted.after([])).toBe("list");
});

it("the reader is local on a solo planner and their person on a hosted one", () => {
  const solo = soloStore();
  expect(solo.get(roomAudienceAtom)).toBe("claude");
  expect(solo.get(readerIdAtom)).toBe("local");

  const hosted = hostedStore();
  const person = { id: "dana", display_name: "Dana" };
  hosted.set(youAtom, { ...hello.you, person });
  expect(hosted.get(roomAudienceAtom)).toBe("people");
  expect(hosted.get(readerIdAtom)).toBe("dana");
});
