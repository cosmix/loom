import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { beforeAll, expect, it, vi } from "vitest";

import fixture from "@/plan/api/fixtures/chat-snapshot.json";
import hello from "@/plan/api/fixtures/hello.json";
import { checklistViewSchema } from "@/plan/api/schema";
import { chatMessageSchema, chatSnapshotSchema } from "@/plan/api/schema-chat";
import type { ChatRow, RoomSnapshot } from "@/plan/api/schema-rooms";
import { runOffer } from "@/plan/offers/actions";
import { featureRolesAtom, type FeatureRole } from "@/plan/members/role-atoms";
import { planSocketAtom, projectAtom, serverInfoAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";
import { applyChatFrame, snapshotAtom } from "./model";
import { ChatPanel, ChatRegistrations } from "./panel";
import { installPanelLifecycle, storeFor } from "./panel-test-kit";
import { roomListsAtom, roomSnapshotAtom } from "./room-model";
import { path, respond, turn } from "./turn-footer-kit";

// Cached before the tests run so a lazy boundary resolves on the next microtask.
beforeAll(async () => {
  await import("./room-content");
});

const dana = { id: "dana", display_name: "Dana" };
const at = "2026-12-03T09:00:00Z";
const row: ChatRow = {
  id: "live-room",
  feature: "demo",
  name: "loom plan: section 05",
  offer: "write-section:05",
  state: "working",
  people: [dana],
  started_by: dana,
  started_at: at,
  last_message_at: at,
  last_message: null,
  ended_by: null,
  ended_at: null,
};
const earlier = { ...row, id: "earlier", name: "Plan kickoff", state: "ended" } satisfies ChatRow;
const room: RoomSnapshot = {
  chat: row,
  messages: [],
  turns: [],
  queue: [],
  prompts: [],
  returned: [],
};
const offer = {
  id: "write-section:05",
  feature: "demo",
  kind: "write_section",
  label: "Write section 05",
  target: null,
} as const;

installPanelLifecycle();

function seat(role: FeatureRole, hosted = true, open: RoomSnapshot | null = null) {
  const store = storeFor();
  const server = store.get(serverInfoAtom)!;
  if (hosted)
    store.set(serverInfoAtom, {
      ...server,
      hosted: { open: false, may_create: false, needs_nickname: false, email_identifies: true },
    });
  store.set(featureRolesAtom, new Map([[row.feature, role]]));
  store.set(roomListsAtom, new Map([[row.feature, [earlier, row]]]));
  store.set(roomSnapshotAtom, open);
  const fake = fakePlanSocket();
  store.set(planSocketAtom, fake.socket);
  render(
    <Provider store={store}>
      <MemoryRouter initialEntries={["/f/demo"]}>
        <ChatRegistrations />
        <ChatPanel />
      </MemoryRouter>
    </Provider>,
  );
  return { store, fake };
}

it("orders live rooms before ended ones and joins a selected row", async () => {
  const { fake } = seat("editor");
  const list = within(await screen.findByRole("list", { name: "Feature chats" }));
  const choices = list.getAllByRole("button");
  expect(choices[0].textContent).toContain(row.name);
  expect(choices[1].textContent).toContain(earlier.name);
  fireEvent.click(choices[1]);
  expect(fake.sent).toContainEqual({ type: "chat", command: "open", chat: earlier.id });
});

it("asks whether to join a live room from the same offer", () => {
  const { fake } = seat("editor");
  act(() => {
    runOffer(offer);
  });
  const question = within(
    screen.getByRole("dialog", { name: /Dana's chat on section 05 is live/ }),
  );
  fireEvent.click(question.getByRole("button", { name: "Join" }));
  expect(fake.sent).toContainEqual({ type: "chat", command: "open", chat: row.id });
  expect(fake.sent.some((message) => message.type === "chat" && message.command === "post")).toBe(
    false,
  );
});

it("starts another room through Post and opens it when acknowledged", () => {
  const { fake } = seat("editor");
  act(() => {
    runOffer(offer);
  });
  fireEvent.click(screen.getByRole("button", { name: "Start another" }));
  const post = fake.sent.find((message) => message.type === "chat" && message.command === "post");
  expect(post).toMatchObject({ chat: null, feature: "demo", offer: offer.id });
  // An offer's opening is Claude's by the offer it names; the command carries no flag for it.
  expect(post).not.toHaveProperty("to_claude");
  if (!post) throw new Error("Missing offer post");
  fake.receive(
    chatMessageSchema.parse({
      type: "chat",
      frame: "room",
      room: "accepted",
      chat: "new",
      client_id: post.client_id,
      id: "opening",
    }),
  );
  expect(fake.sent).toContainEqual({ type: "chat", command: "open", chat: "new" });
});

it("shows the commenter start note and hides End chat", async () => {
  const { store } = seat("commenter", true, room);
  expect(screen.queryByRole("button", { name: "End chat" })).toBeNull();
  act(() => store.set(roomSnapshotAtom, null));
  expect(await screen.findByText("Editors and owners start chats")).toBeTruthy();
});

it("asks before ending a room and names the person who ended it", () => {
  const confirm = vi.spyOn(window, "confirm").mockReturnValueOnce(false).mockReturnValueOnce(true);
  const { fake } = seat("editor", true, room);
  const end = screen.getByRole("button", { name: "End chat" });
  fireEvent.click(end);
  expect(fake.sent).not.toContainEqual(expect.objectContaining({ command: "end" }));
  fireEvent.click(end);
  expect(confirm).toHaveBeenLastCalledWith(
    "End this chat? Claude will write its open questions into the documents before it stops.",
  );
  expect(fake.sent).toContainEqual(expect.objectContaining({ command: "end", chat: row.id }));
  fake.receive(
    chatMessageSchema.parse({
      type: "chat",
      frame: "room",
      room: "ended",
      chat: row.id,
      by: dana,
      cause: "holder",
    }),
  );
  expect(screen.getByText("Ended by Dana")).toBeTruthy();
});

it("draws the open chat's room panel on a solo planner too", async () => {
  const { fake } = seat("editor", false, room);
  expect(await screen.findByText("Chats")).toBeTruthy();
  expect(screen.getByRole("heading", { name: row.name })).toBeTruthy();
  expect(fake.sent).toContainEqual({ type: "chat", command: "open", chat: row.id });
  expect(fake.sent).toContainEqual({ type: "chat", command: "list", feature: row.feature });
});

it("shows recorded messages by author and omits withdrawn and returned messages", async () => {
  const message = {
    id: "m",
    chat: row.id,
    seq: 1,
    author: dana,
    text: "Hello @claude",
    attachments: [],
    to_claude: false,
    note: "Only editors and owners can address Claude.",
    turn: null,
    at,
  };
  seat("editor", true, {
    ...room,
    messages: [
      { ...message, state: "posted" },
      {
        ...message,
        seq: 2,
        id: "claude",
        text: "Read this",
        note: null,
        to_claude: true,
        state: "delivered",
      },
      { ...message, seq: 3, id: "withdrawn", text: "Withdrawn text", state: "withdrawn" },
      { ...message, seq: 4, id: "returned", text: "Returned text", state: "returned" },
    ],
  });
  const log = within(await screen.findByRole("log", { name: "Chat transcript" }));
  const [people, claude] = log.getAllByRole("article");
  expect(within(people).getByText("Dana")).toBeTruthy();
  expect(within(people).getByText(message.note)).toBeTruthy();
  expect(within(claude).getByText("to Claude")).toBeTruthy();
  expect(log.queryByText("Withdrawn text")).toBeNull();
  expect(log.queryByText("Returned text")).toBeNull();
});

it("keeps an earlier session's Diff key when the current session reuses its turn id", async () => {
  vi.stubGlobal("fetch", vi.fn(respond));
  const recorded = turn({ id: "t2" });
  const view = {
    id: "old-record",
    turn_key: "earlier-session/t2",
    message: "old-message",
    asker: dana,
    outcome: "finished",
    stopped_by: null,
    turn: recorded,
  } as const;
  const { store } = seat("editor", true, { ...room, turns: [view] });
  const session = { ...chatSnapshotSchema.parse(fixture).session!, id: "current-session" };
  act(() => {
    applyChatFrame(store, {
      frame: "room",
      room: "turn",
      chat: row.id,
      delta: { op: "session", session },
    });
    applyChatFrame(store, {
      frame: "room",
      room: "turn",
      chat: row.id,
      delta: { op: "turn_added", turn: { ...recorded, open: true, changed_files: [] } },
    });
    applyChatFrame(store, {
      frame: "room",
      room: "turn",
      chat: row.id,
      delta: {
        op: "item_added",
        turn_id: recorded.id,
        item: { type: "text", id: "new", markdown: "New turn" },
      },
    });
  });
  expect(store.get(snapshotAtom).turns).toHaveLength(2);
  expect(store.get(snapshotAtom).turns[0]).toBe(recorded);
  expect(store.get(snapshotAtom).turns[1].items.at(-1)?.id).toBe("new");
  fireEvent.click(await screen.findByText("Changed 1 file"));
  const href = screen.getByRole("link", { name: "Diff" }).getAttribute("href")!;
  const url = new URL(href, "http://localhost");
  expect(url.pathname).toBe("/files/" + path.replace(/^doc\//, ""));
  expect(url.searchParams.get("turn")).toBe(view.turn_key);
});

it("renders an unprompted turn without attributing a question", async () => {
  seat("editor", true, {
    ...room,
    turns: [
      {
        id: "background",
        message: "",
        asker: dana,
        outcome: "finished",
        stopped_by: null,
        turn_key: null,
        turn: turn({ id: "background", changed_files: [] }),
      },
    ],
  });
  const reply = within(await screen.findByRole("region", { name: "Claude turn" }));
  expect(reply.getByText("Claude")).toBeTruthy();
  expect(reply.queryByText(/replying to/)).toBeNull();
});

it("heads a turn with Claude and whose question it answers, under the message it answers", async () => {
  const asked = {
    id: "asked",
    chat: row.id,
    seq: 1,
    author: dana,
    text: "@claude tidy section 3",
    attachments: [],
    to_claude: true,
    note: null,
    state: "delivered" as const,
    turn: "answer",
    at,
  };
  seat("editor", true, {
    ...room,
    messages: [asked],
    turns: [
      {
        id: "answer",
        message: asked.id,
        asker: dana,
        outcome: "finished",
        stopped_by: null,
        turn_key: null,
        turn: turn({ id: "answer", changed_files: [] }),
      },
    ],
  });
  const reply = await screen.findByRole("region", { name: "Claude turn" });
  expect(within(reply).getByText("Claude")).toBeTruthy();
  expect(within(reply).getByText("replying to Dana")).toBeTruthy();
  // The thread line is drawn from the message to the turn that follows it in the same wrapper.
  const question = within(screen.getByRole("log")).getByRole("article");
  expect(question.hasAttribute("data-to-claude")).toBe(true);
  expect(question.nextElementSibling).toBe(reply);
});

it("writes one person's messages in a row as one entry, and a question to Claude on its own", async () => {
  const said = (id: string, seq: number, text: string, extra: object = {}) => ({
    id,
    chat: row.id,
    seq,
    author: dana,
    text,
    attachments: [],
    to_claude: false,
    note: null,
    state: "posted" as const,
    turn: null,
    at,
    ...extra,
  });
  seat("editor", true, {
    ...room,
    messages: [
      said("one", 1, "First thought"),
      said("two", 2, "Second thought"),
      said("ask", 3, "@claude what do you think?", { to_claude: true }),
      said("late", 4, "Much later", { at: "2026-12-03T11:00:00Z" }),
    ],
  });
  const log = within(await screen.findByRole("log", { name: "Chat transcript" }));
  const continues = log
    .getAllByRole("article")
    .map((article) => article.hasAttribute("data-continues"));
  expect(continues).toEqual([false, true, false, false]);
  // The name is drawn once for the entry and stays in the markup of the message that carries on.
  expect(log.getAllByText("Dana")).toHaveLength(4);
  expect(log.getAllByText("Dana").filter((name) => name.closest(".sr-only"))).toHaveLength(1);
});

// The list, its rows, New chat and the way back are pinned in chat-list.test.tsx.
it("writes a chat's first message to Claude, with no switch", async () => {
  const { store } = seat("editor");
  // The route's feature is one the project lists, so a first message may start a chat on it.
  const checklists = hello.checklists.map((item) => checklistViewSchema.parse(item));
  act(() => store.set(projectAtom, { checklists, standalone: [], moves: [] }));
  fireEvent.click(await screen.findByRole("button", { name: "New chat" }));
  const box = await screen.findByRole<HTMLTextAreaElement>("textbox", { name: "Message" });
  // A chat that does not exist yet has one person in it: its first message is for Claude.
  expect(box.placeholder).toBe("Message Claude. @name writes to a person instead");
  expect(screen.queryByRole("switch")).toBeNull();
  expect(screen.queryByText(/Sending starts a chat/)).toBeNull();
  expect(screen.getByRole("button", { name: "Ask Claude" })).toBeTruthy();
});

it("shows the chat in the list's place when one opens by any route", async () => {
  const { store } = seat("editor");
  expect(await screen.findByRole("list", { name: "Feature chats" })).toBeTruthy();
  act(() => store.set(roomSnapshotAtom, room));
  await screen.findByRole("textbox", { name: "Message" });
  expect(screen.queryByRole("list", { name: "Feature chats" })).toBeNull();
  expect(screen.getByRole("heading", { name: row.name })).toBeTruthy();
});

it("keeps the avatars of a room inside their box, so no clip can cut their ring", () => {
  seat("editor", true, room);
  const avatar = document.querySelector<HTMLElement>(".chat-room-people .people-avatar")!;
  expect(avatar.style.getPropertyValue("--presence-avatar-size")).toBe("28px");
  expect(avatar.style.getPropertyValue("--people-bleed")).toBe("0px");
});
