import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { beforeAll, expect, it, vi } from "vitest";

import fixture from "@/plan/api/fixtures/chat-snapshot.json";
import hello from "@/plan/api/fixtures/hello.json";
import { checklistViewSchema } from "@/plan/api/schema";
import { chatSnapshotSchema, type ChatFrame } from "@/plan/api/schema-chat";
import type { ChatRow, RoomSnapshot } from "@/plan/api/schema-rooms";
import { featureRolesAtom } from "@/plan/members/role-atoms";
import {
  authoringAtom,
  planSocketAtom,
  projectAtom,
  serverInfoAtom,
  youAtom,
} from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";
import { applyChatFrame } from "./model";
import { ChatPanel, ChatRegistrations } from "./panel";
import { installPanelLifecycle, storeFor } from "./panel-test-kit";
import { roomOf } from "./room-test-kit";

// Cached before the tests run so a lazy boundary resolves on the next microtask.
beforeAll(async () => {
  await import("./room-content");
});

installPanelLifecycle();

type Obj = Record<string, unknown>;
type Store = ReturnType<typeof storeFor>;
type Fake = ReturnType<typeof fakePlanSocket>;

const FEATURE = "alpha";
const AT = "2026-12-03T09:00:00Z";
// On a solo planner every chat, message and prompt is the planner's own: its id is "local".
const LOCAL = { id: "local", display_name: "Ada" };
const DANA = { public_id: "dana-browser", name: "Dana" };
const SESSION = fixture.session.id;
const BRIDGE_TEXT = "Please update the bridge plan.";

function chatRow(id: string, name: string, state: ChatRow["state"]): ChatRow {
  const ended = state === "ended";
  return {
    id,
    feature: FEATURE,
    name,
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

const WORKING = chatRow("chat-working", "Tidy section 2", "working");
const ENDED = chatRow("chat-ended", "Plan kickoff", "ended");

/** A room snapshot of `row` on a solo planner; the working one has a running turn. */
function soloRoom(row: ChatRow, extra: Partial<RoomSnapshot> = {}): RoomSnapshot {
  const base = roomOf(row.id, FEATURE);
  const turns = base.turns.map((turn) => ({ ...turn, asker: LOCAL }));
  return { ...base, chat: row, turns, ...extra };
}

function message(id: string, seq: number, text: string, chat = WORKING.id) {
  const state = "delivered" as const;
  const base = { id, chat, seq, author: LOCAL, text, attachments: [], to_claude: true };
  return { ...base, note: null, state, turn: null, at: AT };
}

const promptBy = (asker: typeof LOCAL): RoomSnapshot["prompts"][number] => {
  const card = fixture.turns[0].items.find((item) => item.type === "permission");
  const base = { chat: WORKING.id, request_id: "req-1", turn: "t1", asker, card };
  return { ...base, answer: null, answered_by: null, note: null } as never;
};

/** A solo store: no hosted view, no read-only path, a reader with no person. */
function soloStore(holder = { public_id: hello.you.public_id, name: hello.you.name }) {
  const store = storeFor();
  store.set(serverInfoAtom, { ...store.get(serverInfoAtom)!, hosted: undefined, read_only: [] });
  store.set(youAtom, { ...hello.you, person: null });
  store.set(authoringAtom, { holder: { ...holder, away_since: null, frees_at: null } });
  const checklists = hello.checklists.map((item) => checklistViewSchema.parse(item));
  const features = checklists.map((checklist) => ({ ...checklist, feature: FEATURE }));
  store.set(projectAtom, { checklists: features, standalone: [], moves: [] });
  return store;
}

/** The panel inside a router whose route places it: "/f/alpha" for alpha, "/" for no feature. */
function seat(store: Store, where = `/f/${FEATURE}`) {
  const fake = fakePlanSocket();
  store.set(planSocketAtom, fake.socket);
  render(
    <Provider store={store}>
      <MemoryRouter initialEntries={[where]}>
        <ChatRegistrations />
        <ChatPanel />
      </MemoryRouter>
    </Provider>,
  );
  return fake;
}

const play = (store: Store, frame: unknown) => act(() => applyChatFrame(store, frame as ChatFrame));
const listOf = (store: Store, chats: ChatRow[]) =>
  play(store, { frame: "room", room: "list", feature: FEATURE, chats });
const snapshotOf = (store: Store, room: RoomSnapshot) =>
  play(store, { frame: "room", room: "snapshot", ...room });

function sessionFrame(state: string) {
  const snapshot = chatSnapshotSchema.parse(fixture);
  const session = { ...snapshot.session!, state, feature: null, plan: null };
  // The fixture's closing item would draw its whole turn as a closing card, hiding the text.
  const turns = snapshot.turns.map((turn) => ({
    ...turn,
    items: turn.items.filter((item) => !("origin" in item && item.origin === "closing")),
  }));
  const shown = { ...snapshot, session, turns };
  return { frame: "session_snapshot", session_id: SESSION, snapshot: shown };
}

// Every chat command the panel tried to send, captured before the socket's schema reads it.
const chatSent = (fake: Fake): Obj[] =>
  fake.send.mock.calls
    .map(([sent]) => sent as unknown as Obj)
    .filter((sent) => sent.type === "chat");
const commandsOf = (fake: Fake, command: string) =>
  chatSent(fake).filter((sent) => sent.command === command);

const box = () => screen.findByRole<HTMLTextAreaElement>("textbox", { name: "Message" });
const rowButton = (name: string) => screen.findByRole("button", { name: new RegExp(name) });
const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 20)));

/** Opens `row` from the list and applies its room snapshot. */
async function openChat(store: Store, room: RoomSnapshot) {
  fireEvent.click(await rowButton(room.chat.name));
  snapshotOf(store, room);
}

it("a solo feature panel lists its chats and New chat starts one beside them", async () => {
  const store = soloStore();
  const fake = seat(store);
  listOf(store, [WORKING, ENDED]);
  const list = await screen.findByRole("list", { name: "Feature chats" });
  expect(within(list).getByRole("button", { name: new RegExp(WORKING.name) })).toBeTruthy();
  const ended = await screen.findByRole("list", { name: /^Ended/ });
  expect(within(ended).getByRole("button", { name: new RegExp(ENDED.name) })).toBeTruthy();

  fireEvent.click(await screen.findByRole("button", { name: "New chat" }));
  const input = await box();
  expect(input.placeholder).toBe("Message Claude");
  fireEvent.change(input, { target: { value: "second" } });
  fireEvent.click(await screen.findByRole("button", { name: "Send" }));

  const posts = commandsOf(fake, "post");
  expect(posts).toHaveLength(1);
  expect(posts[0]).toMatchObject({ command: "post", feature: FEATURE, text: "second" });
  expect(posts[0].chat ?? null).toBeNull();
  for (const command of ["end", "start", "send"]) expect(commandsOf(fake, command)).toEqual([]);
});

it("a solo chat's composer sends every message to Claude and offers no people", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => Response.json({ people: [{ id: "dana", display_name: "Dana" }] })),
  );
  const store = soloStore();
  const fake = seat(store);
  listOf(store, [WORKING, ENDED]);
  await openChat(store, soloRoom(WORKING));
  const input = await box();
  expect(input.placeholder).toBe("Message Claude");
  for (const draft of ["thanks", "@claude thanks"]) {
    fireEvent.change(input, { target: { value: draft } });
    expect(await screen.findByRole("button", { name: "Send" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Ask Claude" })).toBeNull();
  }
  fireEvent.change(input, { target: { value: "ask @dana" } });
  await settle();
  expect(screen.queryByRole("listbox")).toBeNull();
  expect(screen.queryByRole("option")).toBeNull();
  fireEvent.click(await screen.findByRole("button", { name: "Send" }));
  const posts = commandsOf(fake, "post");
  expect(posts).toHaveLength(1);
  expect(posts[0]).toMatchObject({ command: "post", chat: WORKING.id, text: "ask @dana" });

  const panel = await screen.findByRole("complementary", { name: "Chat" });
  expect(panel.textContent ?? "").not.toMatch(/everyone/i);
  expect(await screen.findByRole("button", { name: "Stop" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Stop for everyone" })).toBeNull();
});

it("a solo browser that does not hold authoring reads a chat and cannot write", async () => {
  const store = soloStore(DANA);
  const fake = seat(store);
  listOf(store, [WORKING]);
  await openChat(store, soloRoom(WORKING, { messages: [message("m-first", 1, "first")] }));
  expect(await screen.findByText("first")).toBeTruthy();
  const input = await box();
  expect(input.disabled).toBe(true);
  expect(await screen.findByText("Dana holds authoring")).toBeTruthy();
  fireEvent.keyDown(input, { key: "Enter" });
  expect(commandsOf(fake, "post")).toEqual([]);

  const stop = screen.queryByRole<HTMLButtonElement>("button", { name: "Stop" });
  if (stop) {
    expect(stop.disabled).toBe(true);
    fireEvent.click(stop);
  }
  expect(commandsOf(fake, "interrupt")).toEqual([]);
});

it("an ended solo chat opens read-only from the list", async () => {
  const store = soloStore();
  seat(store);
  listOf(store, [ENDED, WORKING]);
  const ended = { ...soloRoom(ENDED), turns: [] };
  const messages = [message("m-one", 1, "one", ENDED.id), message("m-two", 2, "two", ENDED.id)];
  await openChat(store, { ...ended, messages });
  expect(await screen.findByText("one")).toBeTruthy();
  expect(await screen.findByText("two")).toBeTruthy();
  expect(screen.queryByRole("textbox", { name: "Message" })).toBeNull();
  expect(await screen.findByRole("button", { name: "New chat" })).toBeTruthy();
});

it("a solo session that is no room sends to its session id", async () => {
  const store = soloStore();
  const fake = seat(store, "/");
  play(store, sessionFrame("working"));
  expect((await screen.findAllByText(BRIDGE_TEXT)).length).toBeGreaterThan(0);

  fireEvent.click(await screen.findByRole("button", { name: "Stop" }));
  const interrupts = commandsOf(fake, "interrupt");
  expect(interrupts).toHaveLength(1);
  expect(interrupts[0]).toMatchObject({ command: "interrupt", session: SESSION });
  expect(interrupts[0].chat ?? null).toBeNull();

  play(store, sessionFrame("idle"));
  const input = await box();
  fireEvent.change(input, { target: { value: "more" } });
  fireEvent.click(await screen.findByRole("button", { name: "Send" }));
  const sends = commandsOf(fake, "send");
  expect(sends).toHaveLength(1);
  expect(sends[0]).toMatchObject({ command: "send", session: SESSION, text: "more" });
});

it("a solo holder sees and answers a prompt in a chat", async () => {
  const room = soloRoom(WORKING, { prompts: [promptBy(LOCAL)] });
  const holder = soloStore();
  const fake = seat(holder);
  listOf(holder, [WORKING]);
  await openChat(holder, room);
  expect(await screen.findByRole("button", { name: /allow/i })).toBeTruthy();
  expect(await screen.findByRole("button", { name: /deny/i })).toBeTruthy();
  fireEvent.click(await screen.findByRole("button", { name: /allow/i }));
  const answers = commandsOf(fake, "permission");
  expect(answers).toHaveLength(1);
  expect(answers[0]).toMatchObject({ command: "permission", chat: WORKING.id });

  cleanup();
  const reader = soloStore(DANA);
  seat(reader);
  listOf(reader, [WORKING]);
  await openChat(reader, room);
  expect((await screen.findAllByLabelText(/^Permission:/)).length).toBeGreaterThan(0);
  expect(screen.queryAllByRole("button", { name: /allow|deny/i })).toEqual([]);
});

it("a solo feature with no open chat shows the new chat first", async () => {
  const hosted = storeFor();
  const hostedView = {
    open: false,
    may_create: false,
    needs_nickname: false,
    email_identifies: true,
  };
  hosted.set(serverInfoAtom, { ...hosted.get(serverInfoAtom)!, hosted: hostedView });
  hosted.set(featureRolesAtom, new Map([[FEATURE, "editor"]]));
  seat(hosted);
  listOf(hosted, [ENDED]);
  expect(await rowButton(ENDED.name)).toBeTruthy();
  expect(screen.queryByRole("textbox", { name: "Message" })).toBeNull();

  cleanup();
  const solo = soloStore();
  seat(solo);
  listOf(solo, [ENDED]);
  expect(await screen.findByText("Every message goes to Claude.")).toBeTruthy();
  expect(await box()).toBeTruthy();
});
