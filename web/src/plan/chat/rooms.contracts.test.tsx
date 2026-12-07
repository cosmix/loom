import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import snapshotFixture from "@/plan/api/fixtures/chat-snapshot.json";
import hello from "@/plan/api/fixtures/hello.json";
import type { RoomSnapshot } from "@/plan/api/schema-rooms";
import { featureRolesAtom, roleFeatureAtom, type FeatureRole } from "@/plan/members/role-atoms";
import {
  authoringAtom,
  connectionAtom,
  planSocketAtom,
  serverInfoAtom,
  youAtom,
} from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";
import { ChatPanel, ChatRegistrations } from "./panel";
import { media } from "./panel-test-kit";
import { roomSnapshotAtom } from "./room-model";

type Obj = Record<string, unknown>;
type Person = { id: string; display_name: string; email: string };

const FEATURE = "demo";
const CHAT = "chat-1";
const NOW = "2026-12-03T09:00:00Z";
const person = (id: string, display_name: string): Person => ({
  id,
  display_name,
  email: `${id}@example.test`,
});
const DANA = person("dana", "Dana");
const PRIYA = person("priya", "Priya");
const CASS = person("cass", "Cass");
const VIC = person("vic", "Vic");
const EVERYONE = [DANA, PRIYA, CASS, VIC];
const HOSTED = { open: false, may_create: false, needs_nickname: false, email_identifies: true };

const TURN_ITEMS = snapshotFixture.turns[0].items;
const bashCard = {
  ...TURN_ITEMS.find((item) => item.type === "permission"),
  tool: "Bash",
  input: JSON.stringify({ command: "ls doc/" }, null, 2),
};

// A working turn Priya asked for; `prompt` is the open permission card of that turn.
function roomOf(people: Person[], extra: Partial<RoomSnapshot> & Obj = {}): RoomSnapshot {
  const user = TURN_ITEMS.find((item) => item.type === "user");
  const turn = { ...snapshotFixture.turns[0], id: "t1", open: true, items: [user] };
  const chat = {
    id: CHAT,
    feature: FEATURE,
    name: "Tidy section 2",
    offer: null,
    state: "working",
    people,
    started_by: PRIYA,
    started_at: NOW,
    last_message_at: NOW,
  };
  const message = {
    id: "m1",
    chat: CHAT,
    seq: 1,
    author: PRIYA,
    text: "Start with section 2",
    attachments: [],
    to_claude: true,
    note: null,
    state: "delivered",
    turn: "t1",
    at: NOW,
  };
  const turns = [{ id: "t1", asker: PRIYA, message: "m1", outcome: "running", stopped_by: null }];
  const view = { ...turns[0], turn };
  const room = { chat, messages: [message], turns: [view], queue: [], prompts: [] };
  return { ...room, returned: [], ...extra } as unknown as RoomSnapshot;
}

type Prompt = RoomSnapshot["prompts"][number];
const promptBy = (asker: Person): Prompt =>
  ({
    chat: CHAT,
    request_id: "req-1",
    turn: "t1",
    asker,
    card: bashCard,
    answer: null,
  }) as unknown as Prompt;

const WAITING = "Waiting for Dana to decide";
const LEFT = "Dana has left. You can answer.";
const WITH_DANA = [DANA, PRIYA, CASS, VIC];
const WITHOUT_DANA = [PRIYA, CASS, VIC];
const BOTH = ["Allow", "Deny"];
type PromptSeat = {
  you: Person;
  role: FeatureRole;
  people: Person[];
  dana: "in the room" | "gone";
  buttons: string[];
  note: string | null;
};
// What each seat in a room sees of Dana's open permission card.
const PROMPT_SEATS: PromptSeat[] = [
  {
    you: PRIYA,
    role: "editor",
    people: WITH_DANA,
    dana: "in the room",
    buttons: [],
    note: WAITING,
  },
  { you: DANA, role: "editor", people: WITH_DANA, dana: "in the room", buttons: BOTH, note: null },
  { you: PRIYA, role: "editor", people: WITHOUT_DANA, dana: "gone", buttons: BOTH, note: LEFT },
  { you: CASS, role: "commenter", people: WITH_DANA, dana: "in the room", buttons: [], note: null },
  { you: CASS, role: "commenter", people: WITHOUT_DANA, dana: "gone", buttons: [], note: null },
  { you: VIC, role: "viewer", people: WITH_DANA, dana: "in the room", buttons: [], note: null },
];

const respond = (body: unknown) =>
  new Response(JSON.stringify(body), { headers: { "content-type": "application/json" } });

function pathOf(input: RequestInfo | URL): string {
  const raw = typeof input === "string" ? input : input instanceof URL ? input.href : input.url;
  return new URL(raw, "http://localhost").pathname;
}

type Seat = { you: Person; role: FeatureRole; room: RoomSnapshot };
// Mounts today's chat panel for a signed-in person on a hosted planner with `seat.room` open.
async function sitIn({ you, role, room }: Seat) {
  cleanup();
  const store = createStore();
  const server = { ...hello.server, project_key: `rooms-${you.id}-${role}`, read_only: [] };
  store.set(serverInfoAtom, { ...server, hosted: HOSTED });
  store.set(youAtom, { public_id: you.id, name: you.display_name, person: you });
  store.set(authoringAtom, { holder: null });
  store.set(connectionAtom, { phase: "open", everOpen: true, lastMessageAt: Date.now() });
  store.set(roleFeatureAtom, FEATURE);
  store.set(featureRolesAtom, new Map([[FEATURE, role]]));
  store.set(roomSnapshotAtom, room);
  const fake = fakePlanSocket();
  store.set(planSocketAtom, fake.socket);
  render(
    <Provider store={store}>
      <MemoryRouter initialEntries={[`/f/${FEATURE}`]}>
        <ChatRegistrations />
        <ChatPanel />
      </MemoryRouter>
    </Provider>,
  );
  const chat = within(screen.getByRole("complementary", { name: "Chat" }));
  // The room's transcript and composer are a lazy chunk, so they arrive after the first render.
  await chat.findByRole("log");
  return { store, fake, chat };
}

const text = (element: Element): string => (element.textContent ?? "").replace(/\s+/g, " ").trim();
const composerOf = (chat: Awaited<ReturnType<typeof sitIn>>["chat"]) =>
  chat.queryByRole("textbox", { name: "Message" });
const toClaudeControls = (chat: Awaited<ReturnType<typeof sitIn>>["chat"], roles: string[]) =>
  roles.flatMap((role) => chat.queryAllByRole(role as "button", { name: /to Claude/i }));
const answerButtons = (chat: Awaited<ReturnType<typeof sitIn>>["chat"]) =>
  chat.queryAllByRole("button", { name: /allow|deny/i }).map((button) => text(button));
const postsSent = (fake: Awaited<ReturnType<typeof sitIn>>["fake"]): Obj[] =>
  fake.send.mock.calls
    .map(([message]) => message as unknown as Obj)
    .filter((message) => message.type === "chat" && message.command === "post");
// The smallest ancestor of `element` whose text contains `needle`.
function ancestorWith(element: Element, needle: string): Element {
  let current: Element = element;
  while (!text(current).includes(needle) && current.parentElement) current = current.parentElement;
  return current;
}
// Room frames after a Post: the server's acknowledgement names the client id it received.
const accepted = (client_id: unknown, id: string) => ({
  type: "chat",
  frame: "room",
  room: "accepted",
  chat: CHAT,
  client_id,
  id,
});

beforeEach(() => {
  localStorage.clear();
  media(true);
  vi.stubGlobal(
    "fetch",
    vi.fn(async (input: RequestInfo | URL) => {
      const body = pathOf(input) === "/api/people" ? { people: EVERYONE } : {};
      return respond(body);
    }),
  );
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

it("chat rooms a commenter's composer offers no way to address Claude", async () => {
  const queued = {
    id: "q1",
    author: DANA,
    first_line: "Please tidy section 3",
    waiting_for_claude: false,
  };
  const room = roomOf([DANA, PRIYA, CASS], { queue: [queued] });

  const commenter = await sitIn({ you: CASS, role: "commenter", room });
  const box = composerOf(commenter.chat);
  expect(box).toBeTruthy();
  expect(toClaudeControls(commenter.chat, ["checkbox", "switch", "button"])).toEqual([]);
  fireEvent.change(box as HTMLTextAreaElement, { target: { value: "@" } });
  const options = await screen.findAllByRole("option");
  const names = options.map((option) => text(option));
  for (const someone of EVERYONE)
    expect(names.some((name) => name.includes(someone.display_name))).toBe(true);
  expect(names.some((name) => /claude/i.test(name))).toBe(false);

  // An editor has no switch either: @claude, offered first in the list, is the one way to ask.
  const editor = await sitIn({ you: PRIYA, role: "editor", room });
  expect(toClaudeControls(editor.chat, ["checkbox", "switch", "button"])).toEqual([]);
  fireEvent.change(composerOf(editor.chat) as HTMLTextAreaElement, { target: { value: "@" } });
  expect(text((await screen.findAllByRole("option"))[0])).toMatch(/^Claude/);
  const line = editor.chat.getByText("Please tidy section 3");
  expect(text(ancestorWith(line, "Dana"))).toContain("Dana");
  expect(editor.chat.queryAllByRole("button", { name: /withdraw/i })).toEqual([]);

  const author = await sitIn({ you: DANA, role: "editor", room });
  expect(author.chat.getAllByRole("button", { name: /withdraw/i })).toHaveLength(1);
});

it("chat rooms a prompt shows Allow and Deny only to its asker while they are in the room", async () => {
  for (const seat of PROMPT_SEATS) {
    const room = roomOf(seat.people, { prompts: [promptBy(DANA)] });
    const { chat } = await sitIn({ you: seat.you, role: seat.role, room });
    const label = `${seat.you.display_name} (${seat.role}) with Dana ${seat.dana}`;
    expect(answerButtons(chat), label).toEqual(seat.buttons);
    for (const note of [WAITING, LEFT]) {
      expect(chat.queryByText(note) !== null, `${label}: ${note}`).toBe(seat.note === note);
    }
    expect(chat.getByRole("button", { name: /^stop/i }), label).toBeTruthy();
  }
});

it("chat rooms a message with no acknowledgement within 5 seconds shows Not sent and Resend reuses its client id", async () => {
  const idle = roomOf([PRIYA], { turns: [], messages: [], prompts: [] });
  const { fake, chat } = await sitIn({ you: PRIYA, role: "editor", room: idle });
  vi.useFakeTimers();
  // Priya is alone in this chat, where untagged words go to Claude: naming Cass keeps the
  // message one for the people, which the transcript draws as soon as it is accepted.
  const words = "@Cass hello";

  fireEvent.change(composerOf(chat) as HTMLTextAreaElement, { target: { value: words } });
  fireEvent.click(chat.getByRole("button", { name: "Send" }));
  const [first] = postsSent(fake);
  expect(postsSent(fake)).toHaveLength(1);
  const clientId = first.client_id;
  expect(typeof clientId).toBe("string");

  act(() => vi.advanceTimersByTime(4999));
  expect(chat.queryByText("Not sent")).toBeNull();
  act(() => vi.advanceTimersByTime(1));
  expect(chat.getByText("Not sent")).toBeTruthy();

  fireEvent.click(chat.getByRole("button", { name: "Resend" }));
  const sent = postsSent(fake);
  expect(sent).toHaveLength(2);
  expect(sent[1].client_id).toBe(clientId);
  expect(sent[1].text).toBe(words);

  fake.receive(accepted(clientId, "m-hello"));
  expect(chat.queryByText("Not sent")).toBeNull();
  expect(chat.getAllByText(words)).toHaveLength(1);

  vi.useRealTimers();
  const viewer = await sitIn({ you: VIC, role: "viewer", room: idle });
  expect(composerOf(viewer.chat)).toBeNull();
});
