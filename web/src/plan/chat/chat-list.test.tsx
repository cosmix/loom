import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { beforeAll, describe, expect, it, vi } from "vitest";

import fixture from "@/plan/api/fixtures/chat-snapshot.json";
import hello from "@/plan/api/fixtures/hello.json";
import { checklistViewSchema } from "@/plan/api/schema";
import { chatSnapshotSchema } from "@/plan/api/schema-chat";
import type { ChatRow, RoomSnapshot } from "@/plan/api/schema-rooms";
import type { ChatAttachment } from "@/plan/attachments";
import { watchFollowInput } from "@/plan/live/follow-input";
import { featureRolesAtom, type FeatureRole } from "@/plan/members/role-atoms";
import { planSocketAtom, projectAtom, serverInfoAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";
import { attachTo } from "./attach-target";
import { orderChats } from "./chat-list";
import { heldWords, nextWords } from "./chat-list-tray";
import { chatMentionsAtom, type ChatMention } from "./chat-mentions";
import { focusComposerAtom } from "./composer-hooks";
import { ChatPanel, ChatRegistrations } from "./panel";
import { installPanelLifecycle, media, storeFor } from "./panel-test-kit";
import { roomDraftAtom, roomDraftsAtom } from "./room-drafts";
import { applySessionFrame, roomListsAtom, roomSnapshotAtom, selectRoomAtom } from "./room-model";
import { roomViewAtom } from "./room-panel-state";
import { chatSheetOpenAtom } from "./sheet-state";

// Cached before the tests run so a lazy boundary resolves on the next microtask.
beforeAll(async () => {
  await import("./room-content");
});

installPanelLifecycle();

const dana = { id: "dana", display_name: "Dana" };
const eli = { id: "eli", display_name: "Eli" };
const hoursAgo = (hours: number) => new Date(Date.now() - hours * 3600_000).toISOString();
const chat = (id: string, name: string, state: ChatRow["state"], hours: number): ChatRow => ({
  id,
  feature: "demo",
  name,
  offer: null,
  state,
  people: state === "ended" ? [] : [dana, eli],
  started_by: dana,
  started_at: hoursAgo(hours + 1),
  last_message_at: hoursAgo(hours),
  last_message: null,
  ended_by: null,
  ended_at: null,
});
const said = (
  row: ChatRow,
  last: Partial<NonNullable<ChatRow["last_message"]>>,
  extra: Partial<ChatRow> = {},
): ChatRow => ({
  ...row,
  last_message: {
    author: eli,
    by_claude: false,
    excerpt: "Can we split the second stage?",
    attachment: null,
    at: row.last_message_at!,
    ...last,
  },
  ...extra,
});
const working = chat("working", "Section 05 review", "working", 1);
const idle = chat("idle", "Viewer role wording", "idle", 3);
const waiting = chat("waiting", "Glossary pass", "needs_answer", 5);
const ended = chat("ended", "Plan kickoff", "ended", 2);
const ROWS = [ended, waiting, idle, working];
const room = (row: ChatRow): RoomSnapshot => ({
  chat: row,
  messages: [],
  turns: [],
  queue: [],
  prompts: [],
  returned: [],
});
const mention = (row: ChatRow, count: number, by: string[], hours = 0): ChatMention => ({
  feature: row.feature,
  chat: row.id,
  title: row.name,
  count,
  by,
  at: hoursAgo(hours),
});

type Seat = {
  role?: FeatureRole;
  rows?: ChatRow[];
  mentions?: ChatMention[];
  sheet?: boolean;
  /** The server takes no chat (Claude is absent), as the hosted planner reports it. */
  readOnly?: boolean;
};

const CLAUDE_ABSENT = { what: "claude", message: "Claude is not available.", fix: "" } as const;

function seat(options: Seat = {}) {
  const { role = "editor", rows = ROWS, mentions = [], sheet = false } = options;
  const store = storeFor();
  store.set(serverInfoAtom, {
    ...store.get(serverInfoAtom)!,
    read_only: options.readOnly ? [CLAUDE_ABSENT] : [],
    hosted: { open: false, may_create: false, needs_nickname: false, email_identifies: true },
  });
  // The route's feature is one the project lists, so an editor may start a chat on it.
  const checklists = hello.checklists.map((item) => checklistViewSchema.parse(item));
  store.set(projectAtom, { checklists, standalone: [], moves: [] });
  store.set(featureRolesAtom, new Map([["demo", role]]));
  store.set(roomListsAtom, new Map([["demo", rows]]));
  store.set(chatMentionsAtom, mentions);
  if (sheet) {
    media(false);
    store.set(chatSheetOpenAtom, true);
  }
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

const list = async () => within(await screen.findByRole("list", { name: "Feature chats" }));
const rowOf = (row: ChatRow) =>
  document.querySelector<HTMLButtonElement>(`[data-chat-row="${row.id}"]`)!;
const bar = () => within(document.querySelector<HTMLElement>(".chat-bar")!);
/**
 * Waits for the list to end a request for the box. `findBy` resolves on the DOM change, which on a
 * loaded machine can come before the effect that subscribes the list to the request.
 */
const requestEnds = (store: ReturnType<typeof storeFor>) =>
  waitFor(() => {
    if (store.get(focusComposerAtom)) throw new Error("the request for the box is still set");
  });
const headings = () => screen.getAllByRole("heading").map((heading) => heading.textContent);
/** The new chat's one line above its box. */
const GUIDE = "Your first message starts the chat. Everyone on this feature can read it.";
const passage: ChatAttachment = {
  kind: "source",
  path: "doc/product/demo/section_06.md",
  anchor: "roles",
  text: "The viewer role reads comments and reviews.",
  lines: { start: 12, end: 14 },
  stageId: null,
  hash: null,
};
const file: ChatAttachment = {
  kind: "file",
  id: "f1",
  name: "review-notes.pdf",
  media_type: "application/pdf",
  bytes: 48_213,
};
const NEW_CHAT = { feature: "demo", chat: null };
/** Puts attachments in the new chat's draft and leaves the view where it is. */
const hold = (store: ReturnType<typeof storeFor>, ...held: ChatAttachment[]) =>
  act(() =>
    store.set(roomDraftsAtom, NEW_CHAT, (draft) => ({
      ...draft,
      attachments: [...draft.attachments, ...held],
    })),
  );
const newChatHolds = (store: ReturnType<typeof storeFor>) =>
  store.get(roomDraftAtom(NEW_CHAT)).attachments;
/** The attachments in the box of the chat on screen. */
const boxed = () =>
  within(document.querySelector<HTMLElement>(".chat-composer")!).getByRole("group", {
    name: "Pending attachments",
  });

describe("the order of the rows", () => {
  it("puts the chats that mention the reader first, newest mention first", () => {
    const mentions = [mention(ended, 1, ["Eli"], 1), mention(idle, 2, ["Dana"], 2)];
    const { live, ended: tail } = orderChats(ROWS, mentions);
    expect(live.map((row) => row.id)).toEqual(["ended", "idle", "working", "waiting"]);
    expect(tail).toEqual([]);
  });

  it("lists live chats by their last message and ended ones in a group after them", async () => {
    seat();
    const rows = (await list()).getAllByRole("button");
    expect(rows.map((row) => row.dataset.chatRow)).toEqual(["working", "idle", "waiting", "ended"]);
    const group = screen.getByRole("list", { name: "Ended 1" });
    expect(within(group).getAllByRole("button")).toEqual([rowOf(ended)]);
  });
});

describe("the list view", () => {
  it("is the panel with no chat open: its title, the rows, and no box under them", async () => {
    const { store } = seat();
    await list();
    expect(store.get(roomViewAtom)).toBe("list");
    expect(headings()).toEqual(["Chats 4", "Ended 1"]);
    expect(screen.queryByRole("textbox", { name: "Message" })).toBeNull();
    expect(screen.queryByText(GUIDE)).toBeNull();
  });

  it("says a chat's state when it has something to say, and who started it otherwise", async () => {
    seat();
    await list();
    expect(within(rowOf(working)).getByText("Working")).toBeTruthy();
    expect(rowOf(working).textContent).not.toContain("Started by");
    expect(within(rowOf(waiting)).getByText("Needs an answer")).toBeTruthy();
    // Idle says nothing; the Ended heading has said the group's state.
    expect(within(rowOf(idle)).getByText("Started by Dana")).toBeTruthy();
    expect(rowOf(idle).textContent).not.toContain("Idle");
    expect(within(rowOf(ended)).getByText("Started by Dana")).toBeTruthy();
    expect(rowOf(ended).textContent).not.toContain("Ended");
  });

  it("says who spoke last and what, on the line that would say who started the chat", async () => {
    seat({ rows: [said(idle, {}), said(working, { by_claude: true, author: null })] });
    await list();
    const quiet = rowOf(idle).querySelector(".chat-room-row-by")!;
    expect(quiet.textContent).toBe("Eli: Can we split the second stage?");
    expect(rowOf(idle).textContent).not.toContain("Started by");
    // The starter stays in the tooltip, and a state keeps its words in place of the line.
    expect(rowOf(idle).getAttribute("title")).toBe("Started by Dana");
    expect(rowOf(working).querySelector(".chat-room-row-by")).toBeNull();
    expect(within(rowOf(working)).getByText("Working")).toBeTruthy();
  });

  it("names Claude's reply, and says what was sent when a message has no words", async () => {
    const reply = said(idle, { by_claude: true, author: null, excerpt: "Done: see section 2." });
    const file = said(waiting, { excerpt: "", attachment: "file" }, { state: "idle" });
    const passage = said(working, { excerpt: "", attachment: "source" }, { state: "idle" });
    const nothing = said(ended, { excerpt: "", attachment: null }, { state: "idle" });
    seat({ rows: [reply, file, passage, nothing] });
    await list();
    const line = (row: ChatRow) => rowOf(row).querySelector(".chat-room-row-by")!.textContent;
    expect(line(reply)).toBe("Claude: Done: see section 2.");
    expect(line(file)).toBe("Eli sent a file");
    expect(line(passage)).toBe("Eli sent a passage");
    expect(line(nothing)).toBe("Started by Dana");
  });

  it("says who ended an ended chat when it is known, else what was said last", async () => {
    const byEli = said(ended, {}, { ended_by: eli, ended_at: hoursAgo(2) });
    const byItself = said({ ...ended, id: "alone", name: "Alone" }, {});
    seat({ rows: [byEli, byItself] });
    await list();
    expect(rowOf(byEli).querySelector(".chat-room-row-by")!.textContent).toBe("Ended by Eli");
    expect(rowOf(byItself).querySelector(".chat-room-row-by")!.textContent).toBe(
      "Eli: Can we split the second stage?",
    );
  });

  it("keeps the mention and the draft lines above the last message", async () => {
    const row = said(idle, {});
    const { store } = seat({ rows: [row], mentions: [mention(row, 1, ["Salata"])] });
    await list();
    act(() =>
      store.set(roomDraftsAtom, { feature: "demo", chat: row.id }, (draft) => ({
        ...draft,
        text: "my unsent words",
      })),
    );
    const lines = [...rowOf(row).querySelectorAll(".chat-room-row-line")];
    expect(lines.map((line) => line.getAttribute("data-signal") ?? "text")).toEqual([
      "text",
      "text",
      "mention",
      "draft",
    ]);
  });

  it("gives a row its last activity and names the people in it once, for a screen reader", async () => {
    seat();
    await list();
    const time = rowOf(idle).querySelector("time")!;
    expect(time.textContent).toBe("3 h ago");
    expect(time.getAttribute("title")).toMatch(/^Last message: /);
    expect(rowOf(idle).getAttribute("title")).toBe("Started by Dana");
    expect(within(rowOf(idle)).getByText("Here now: Dana and Eli")).toBeTruthy();
    // The avatars are drawn for sight: the row holds no second group that names the people.
    expect(rowOf(idle).querySelector('[role="group"]')).toBeNull();
    expect(rowOf(ended).textContent).not.toContain("Here now");
  });

  it("marks the chat that mentions the reader with who did and how often, above the others", async () => {
    seat({ mentions: [mention(idle, 2, ["Salata"])] });
    const rows = (await list()).getAllByRole("button");
    expect(rows[0]).toBe(rowOf(idle));
    const marked = rowOf(idle).closest("li")!;
    expect(marked.hasAttribute("data-mentioned")).toBe(true);
    expect(within(marked).getByText("Salata mentioned you")).toBeTruthy();
    expect(within(marked).getByText("2 mentions")).toBeTruthy();
    // The mention is a line of its own: the row still says who started the chat.
    expect(within(marked).getByText("Started by Dana")).toBeTruthy();
    expect(rowOf(working).closest("li")!.hasAttribute("data-mentioned")).toBe(false);
    expect(within(rowOf(working)).queryByText(/mentioned you/)).toBeNull();
  });

  it("shows the reader's unsent words on the chat they were written in", async () => {
    const { store } = seat();
    await list();
    expect(screen.queryByText("Draft")).toBeNull();
    act(() =>
      store.set(roomDraftsAtom, { feature: "demo", chat: idle.id }, (draft) => ({
        ...draft,
        text: "The viewer role\nshould see resolved threads",
      })),
    );
    const line = within(rowOf(idle)).getByText("Draft").parentElement!;
    expect(line.textContent).toBe("Draft The viewer role should see resolved threads");
    expect(within(rowOf(working)).queryByText("Draft")).toBeNull();
  });

  it("keeps a row for the new chat the reader began to write, which leads back to it", async () => {
    const { store } = seat();
    await list();
    act(() =>
      store.set(roomDraftsAtom, { feature: "demo", chat: null }, (draft) => ({
        ...draft,
        text: "Should plans inherit reviewers?",
      })),
    );
    const begun = (await list()).getAllByRole("button")[0];
    expect(begun.textContent).toBe("New chatDraft Should plans inherit reviewers?");
    fireEvent.click(begun);
    const box = await screen.findByRole<HTMLTextAreaElement>("textbox", { name: "Message" });
    expect(box.value).toBe("Should plans inherit reviewers?");
  });

  it("moves between the rows with the arrow keys, Home and End", async () => {
    seat();
    const rows = (await list()).getAllByRole("button");
    rows[0].focus();
    fireEvent.keyDown(rows[0], { key: "ArrowDown" });
    expect(document.activeElement).toBe(rows[1]);
    fireEvent.keyDown(rows[1], { key: "End" });
    expect(document.activeElement).toBe(rows[3]);
    fireEvent.keyDown(rows[3], { key: "ArrowDown" });
    expect(document.activeElement).toBe(rows[3]);
    fireEvent.keyDown(rows[3], { key: "Home" });
    expect(document.activeElement).toBe(rows[0]);
  });

  it("says the chats are loading until the feature's list arrives", async () => {
    const { store } = seat();
    act(() => store.set(roomListsAtom, new Map()));
    expect(await screen.findByText("Loading chats…")).toBeTruthy();
    expect(screen.queryByText("No chats yet")).toBeNull();
  });
});

describe("going into a chat and back", () => {
  it("opens the chat a row names and moves the focus to its title", async () => {
    const { store, fake } = seat();
    await list();
    fireEvent.click(rowOf(idle));
    expect(fake.sent).toContainEqual({ type: "chat", command: "open", chat: idle.id });
    expect(store.get(roomViewAtom)).toBe("chat");
    const title = screen.getByRole("heading", { name: idle.name });
    expect(document.activeElement).toBe(title);
    expect(screen.queryByRole("list", { name: "Feature chats" })).toBeNull();
  });

  it("goes back to the list, to the row of the chat it left, which keeps the wash", async () => {
    const { store } = seat();
    await list();
    fireEvent.click(rowOf(idle));
    act(() => store.set(roomSnapshotAtom, room(idle)));
    await screen.findByRole("textbox", { name: "Message" });
    fireEvent.click(bar().getByRole("button", { name: "Back to chats" }));
    expect(store.get(selectRoomAtom)).toBeNull();
    await list();
    expect(document.activeElement).toBe(rowOf(idle));
    expect(rowOf(idle).closest("li")!.hasAttribute("data-last")).toBe(true);
    expect(rowOf(working).closest("li")!.hasAttribute("data-last")).toBe(false);
  });

  it("leaves the focus alone when a chat opens by another route than the reader's press", async () => {
    const { store } = seat();
    const rows = (await list()).getAllByRole("button");
    rows[0].focus();
    act(() => store.set(roomSnapshotAtom, room(idle)));
    await screen.findByRole("textbox", { name: "Message" });
    expect(document.activeElement).not.toBe(screen.getByRole("heading", { name: idle.name }));
  });

  it("counts the mentions waiting in other chats on the way back, and lists them", async () => {
    const mentions = [mention(working, 2, ["Salata"], 1), mention(waiting, 1, ["Ada", "Bo"], 2)];
    const { store } = seat({ mentions });
    act(() => store.set(roomSnapshotAtom, room(idle)));
    await screen.findByRole("textbox", { name: "Message" });
    const back = bar().getByRole("button", { name: "Back to chats, 3 mentions in other chats" });
    expect(back.querySelector(".chat-mention-count")!.textContent).toBe("3");
    const lines = within(screen.getByRole("list", { name: "Chats that mention you" }));
    expect(lines.getAllByRole("button")).toHaveLength(2);
    fireEvent.click(
      lines.getByRole("button", { name: /Salata mentioned you in Section 05 review/ }),
    );
    expect(store.get(selectRoomAtom)).toBe(working.id);
    // The chat on screen has no line and is not counted: its mentions are in its transcript.
    expect(
      bar().getByRole("button", { name: "Back to chats, 1 mention in other chats" }),
    ).toBeTruthy();
  });
});

describe("a session that is no chat of the list", () => {
  it("keeps the panel until the reader asks for the chats, where it has a row to return by", async () => {
    const { store } = seat();
    await list();
    const parsed = chatSnapshotSchema.parse(fixture);
    const session = { ...parsed.session!, feature: "demo", name: "Write section 06" };
    const snapshot = { ...parsed, session };
    act(() =>
      applySessionFrame(
        store,
        { frame: "session_snapshot", session_id: session.id, snapshot },
        (state) => state,
      ),
    );
    expect(store.get(roomViewAtom)).toBe("session");
    // The session is not one of the chats, so the way to them is not a way back.
    fireEvent.click(bar().getByRole("button", { name: "Chats" }));
    expect(store.get(roomViewAtom)).toBe("list");
    const first = (await list()).getAllByRole("button")[0];
    // The row says what the head says: the session's name from the first paint, while its brief
    // request loads, never "Chat" in between (the request has no server here, so it ends in an
    // error and the name stands).
    expect(first.querySelector("strong")!.textContent).toBe("Write section 06");
    await waitFor(() =>
      expect(first.querySelector("strong")!.textContent).toBe("Write section 06"),
    );
    fireEvent.click(first);
    expect(store.get(roomViewAtom)).toBe("session");
  });

  it("returns the focus to the session's row, never to New chat", async () => {
    const { store } = seat();
    await list();
    const parsed = chatSnapshotSchema.parse(fixture);
    const session = { ...parsed.session!, feature: "demo", name: "Write section 06" };
    act(() =>
      applySessionFrame(
        store,
        {
          frame: "session_snapshot",
          session_id: session.id,
          snapshot: { ...parsed, session },
        },
        (state) => state,
      ),
    );
    fireEvent.click(bar().getByRole("button", { name: "Chats" }));
    await list();
    expect(document.activeElement).not.toBe(bar().getByRole("button", { name: "New chat" }));
    expect(document.activeElement?.getAttribute("data-chat-row")).toBe(session.id);
  });
});

describe("New chat", () => {
  it("stands in the bar of the list and of a chat, for an editor", async () => {
    const { store } = seat();
    await list();
    expect(bar().getByRole("button", { name: "New chat" })).toBeTruthy();
    act(() => store.set(roomSnapshotAtom, room(idle)));
    await screen.findByRole("textbox", { name: "Message" });
    expect(bar().getByRole("button", { name: "New chat" })).toBeTruthy();
  });

  it("opens a new chat on the box, under its own title, with one line above the box", async () => {
    const { store } = seat();
    await list();
    fireEvent.click(bar().getByRole("button", { name: "New chat" }));
    expect(store.get(roomViewAtom)).toBe("new");
    const box = await screen.findByRole("textbox", { name: "Message" });
    expect(document.activeElement).toBe(box);
    expect(headings()).toEqual(["New chat"]);
    // What chats are is the empty list's to say: the new chat says only what sending does.
    expect(screen.getByText(GUIDE).closest(".chat-room-guide")!.textContent).toBe(GUIDE);
    // The view is the new chat: its bar offers the way back and no second New chat.
    expect(bar().queryByRole("button", { name: "New chat" })).toBeNull();
    fireEvent.click(bar().getByRole("button", { name: "Back to chats" }));
    await list();
    expect(document.activeElement).toBe(bar().getByRole("button", { name: "New chat" }));
  });

  it("takes the request for the box from the list, as the c key and Mention in chat make it", async () => {
    const { store } = seat();
    await list();
    act(() => store.set(focusComposerAtom, true));
    const box = await screen.findByRole("textbox", { name: "Message" });
    expect(store.get(roomViewAtom)).toBe("new");
    expect(document.activeElement).toBe(box);
  });

  it.each<FeatureRole>(["commenter", "viewer"])(
    "is absent for a %s, who is told who starts chats",
    async (role) => {
      const { store } = seat({ role });
      await list();
      expect(screen.queryByRole("button", { name: "New chat" })).toBeNull();
      expect(screen.getByText("Editors and owners start chats")).toBeTruthy();
      // A request for the box has no box to land in: it ends here.
      act(() => store.set(focusComposerAtom, true));
      await requestEnds(store);
      expect(store.get(focusComposerAtom)).toBe(false);
      expect(store.get(roomViewAtom)).toBe("list");
      act(() => store.set(roomSnapshotAtom, room(idle)));
      await screen.findByRole("log");
      expect(screen.queryByRole("button", { name: "New chat" })).toBeNull();
    },
  );
});

describe("a feature with no chat yet", () => {
  const state = async () => within(await screen.findByRole("region", { name: "No chats yet" }));
  const start = () => screen.getByRole("button", { name: "Start a chat" });

  it.each<FeatureRole>(["editor", "commenter", "viewer"])(
    "lands a %s on the list, which says what chats here are",
    async (role) => {
      const { store } = seat({ role, rows: [] });
      const empty = await state();
      expect(store.get(roomViewAtom)).toBe("list");
      expect(headings()).toEqual(["Chats", "No chats yet"]);
      expect(screen.queryByRole("textbox", { name: "Message" })).toBeNull();
      expect(screen.queryByRole("list", { name: "Feature chats" })).toBeNull();
      expect(empty.getByText(/^Chats here are shared/).textContent).toBe(
        "Chats here are shared with everyone on this feature. @name brings a person in.",
      );
      expect(empty.getByText(/^Claude answers/).textContent).toBe(
        "Claude answers your messages. In talk between people, @claude asks Claude.",
      );
      expect(bar().getByRole("button", { name: "Collapse chat" })).toBeTruthy();
      expect(screen.queryByText("Loading chats…")).toBeNull();
    },
  );

  it("gives a person who may start one a single primary, after the bar in the tab order", async () => {
    seat({ rows: [] });
    const empty = await state();
    const controls = within(screen.getByRole("complementary", { name: "Chat" }))
      .getAllByRole("button")
      .map((button) => button.textContent);
    expect(controls).toEqual([" New chat", "", "Start a chat"]);
    expect(empty.getAllByRole("button")).toEqual([start()]);
    expect(start().dataset.look).toBe("primary");
    expect(bar().getByRole("button", { name: "New chat" }).dataset.look).toBe("secondary");
    expect(empty.queryByText(/Editors and owners/)).toBeNull();
  });

  it("tells an editor on a server that takes no chat when one can start, with no button", async () => {
    seat({ rows: [], readOnly: true });
    const empty = await state();
    expect(empty.queryByRole("button")).toBeNull();
    expect(
      empty.getByText("You can start a chat once Claude is available on this planner."),
    ).toBeTruthy();
    expect(empty.queryByText(/Editors and owners/)).toBeNull();
  });

  it("opens the new chat on its box, and comes back with the focus on Start a chat", async () => {
    const { store } = seat({ rows: [] });
    await state();
    fireEvent.click(start());
    expect(store.get(roomViewAtom)).toBe("new");
    const box = await screen.findByRole("textbox", { name: "Message" });
    expect(document.activeElement).toBe(box);
    expect(headings()).toEqual(["New chat"]);
    expect(screen.getByText(GUIDE)).toBeTruthy();
    // The new chat says none of what the empty list said.
    expect(screen.queryByText(/Claude answers/)).toBeNull();
    fireEvent.click(bar().getByRole("button", { name: "Back to chats" }));
    await state();
    expect(store.get(roomViewAtom)).toBe("list");
    expect(document.activeElement).toBe(start());
  });

  it("comes back to Start a chat from the bar's New chat too", async () => {
    seat({ rows: [] });
    await state();
    fireEvent.click(bar().getByRole("button", { name: "New chat" }));
    await screen.findByRole("textbox", { name: "Message" });
    fireEvent.click(bar().getByRole("button", { name: "Back to chats" }));
    await state();
    expect(document.activeElement).toBe(start());
  });

  it("takes a request for the box to the new chat, with what was attached", async () => {
    const { store } = seat({ rows: [] });
    await state();
    act(() => {
      attachTo(store, passage);
      store.set(focusComposerAtom, true);
    });
    const box = await screen.findByRole("textbox", { name: "Message" });
    expect(store.get(roomViewAtom)).toBe("new");
    expect(document.activeElement).toBe(box);
    expect(boxed().textContent).toContain("The viewer role reads comments and reviews.");
    expect(newChatHolds(store)).toEqual([passage]);
  });

  it.each<[FeatureRole, string]>([
    ["commenter", "Once one exists, you can read it and join in."],
    ["viewer", "Once one exists, you can read it."],
  ])("tells a %s who starts chats and what they do once one exists", async (role, then) => {
    const { store } = seat({ role, rows: [] });
    const empty = await state();
    expect(empty.queryByRole("button")).toBeNull();
    expect(screen.queryByRole("button", { name: "New chat" })).toBeNull();
    const who = empty.getByText("Editors and owners start chats.").parentElement!;
    expect(who.textContent).toBe("Editors and owners start chats. " + then);
    // The state says it once: the foot's note is the populated list's.
    expect(screen.getAllByText(/Editors and owners start chats/)).toHaveLength(1);
    // A request for the box has no box to land in: it ends here.
    act(() => store.set(focusComposerAtom, true));
    await requestEnds(store);
    expect(store.get(focusComposerAtom)).toBe(false);
    expect(store.get(roomViewAtom)).toBe("list");
  });

  it("keeps the row of a new chat the reader began to write above the state", async () => {
    const { store } = seat({ rows: [] });
    await state();
    act(() =>
      store.set(roomDraftsAtom, { feature: "demo", chat: null }, (draft) => ({
        ...draft,
        text: "Should plans inherit reviewers?",
      })),
    );
    const begun = (await list()).getByRole("button");
    expect(begun.textContent).toBe("New chatDraft Should plans inherit reviewers?");
    expect(begun.compareDocumentPosition(start()) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });
});

describe("the attachments a reader holds with no chat open", () => {
  const tray = () => within(document.querySelector<HTMLElement>(".chat-list-tray")!);
  const send = (text: string) => {
    const box = screen.getByRole("textbox", { name: "Message" });
    fireEvent.change(box, { target: { value: text } });
    fireEvent.keyDown(box, { key: "Enter" });
  };

  it("keeps the list when something is attached, and its tray shows it", async () => {
    const { store } = seat();
    await list();
    act(() => void attachTo(store, passage));
    expect(store.get(roomViewAtom)).toBe("list");
    expect(tray().getByRole("heading").textContent).toBe("1 passage ready to send");
  });

  it("draws no tray while nothing is held", async () => {
    seat();
    await list();
    expect(tray().queryByRole("heading")).toBeNull();
    expect(tray().queryByRole("group", { name: "Pending attachments" })).toBeNull();
    expect(tray().queryByRole("button")).toBeNull();
    expect(document.querySelector(".chat-list-tray")!.textContent).toBe("");
  });

  it("says how many are held and where they can go, and lets each be removed", async () => {
    const { store } = seat();
    await list();
    hold(store, file, passage);
    expect(tray().getByRole("heading").textContent).toBe("2 attachments ready to send");
    expect(tray().getByText("Start a new chat to send them.")).toBeTruthy();
    // The list has no box, so nothing here is a "next message".
    expect(screen.queryByText(/next message/)).toBeNull();
    expect(tray().getByRole("button", { name: "New chat" }).dataset.look).toBe("secondary");
    fireEvent.click(tray().getByRole("button", { name: "Remove review-notes.pdf" }));
    expect(tray().getByRole("heading").textContent).toBe("1 passage ready to send");
    expect(tray().getByText("Start a new chat to send it.")).toBeTruthy();
    expect(newChatHolds(store)).toEqual([passage]);
    fireEvent.click(tray().getByRole("button", { name: /^Remove / }));
    expect(tray().queryByRole("heading")).toBeNull();
    expect(tray().queryByRole("button")).toBeNull();
  });

  it("keeps them with the new chat when a row opens another, whose post takes none", async () => {
    const { store, fake } = seat();
    await list();
    hold(store, passage);
    fireEvent.click(rowOf(idle));
    act(() => store.set(roomSnapshotAtom, room(idle)));
    await screen.findByRole("textbox", { name: "Message" });
    expect(screen.queryByRole("group", { name: "Pending attachments" })).toBeNull();
    send("About something else");
    await waitFor(() =>
      expect(fake.sent).toContainEqual(
        expect.objectContaining({
          command: "post",
          chat: idle.id,
          text: "About something else",
          attachments: [],
        }),
      ),
    );
    expect(newChatHolds(store)).toEqual([passage]);
  });

  it("carries them into New chat, whose first message takes them", async () => {
    const { store, fake } = seat();
    await list();
    hold(store, passage);
    fireEvent.click(tray().getByRole("button", { name: "New chat" }));
    const box = await screen.findByRole("textbox", { name: "Message" });
    expect(store.get(roomViewAtom)).toBe("new");
    expect(document.activeElement).toBe(box);
    expect(boxed().textContent).toContain("The viewer role reads comments and reviews.");
    send("A new chat about it");
    await waitFor(() =>
      expect(fake.sent).toContainEqual(
        expect.objectContaining({
          command: "post",
          chat: null,
          feature: "demo",
          attachments: [expect.objectContaining({ path: passage.path })],
        }),
      ),
    );
  });

  it("keeps them through a chat the reader only looks into", async () => {
    const { store, fake } = seat();
    await list();
    hold(store, passage);
    fireEvent.click(rowOf(idle));
    act(() => store.set(roomSnapshotAtom, room(idle)));
    await screen.findByRole("textbox", { name: "Message" });
    fireEvent.click(bar().getByRole("button", { name: "Back to chats" }));
    await list();
    expect(tray().getByRole("heading").textContent).toBe("1 passage ready to send");
    expect(fake.sent).not.toContainEqual(expect.objectContaining({ command: "post" }));
  });

  it("points an empty list's holder at Start a chat, with no second button", async () => {
    const { store } = seat({ rows: [] });
    await screen.findByRole("region", { name: "No chats yet" });
    hold(store, passage);
    expect(tray().getByText("Start a chat to send it.")).toBeTruthy();
    expect(tray().queryByRole("button", { name: "New chat" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Start a chat" }));
    await screen.findByRole("textbox", { name: "Message" });
    expect(boxed().textContent).toContain("The viewer role reads comments and reviews.");
  });

  it("tells a commenter who starts the chat that would take it", async () => {
    const { store } = seat({ role: "commenter" });
    await list();
    hold(store, passage);
    expect(tray().getByRole("heading").textContent).toBe("1 passage held");
    expect(
      tray().getByText("It waits for a new chat, which editors and owners start."),
    ).toBeTruthy();
    expect(tray().queryByRole("button", { name: "New chat" })).toBeNull();
    expect(screen.getByText("Editors and owners start chats")).toBeTruthy();
  });

  it("tells an editor on a server that takes no chat what they can do with what they hold", async () => {
    const { store } = seat({ readOnly: true });
    await list();
    hold(store, passage);
    expect(tray().getByText("You can send it once a chat can be started.")).toBeTruthy();
    expect(tray().queryByRole("button", { name: "New chat" })).toBeNull();
  });

  it("promises an editor on such a server a chat only once one can be started", async () => {
    const { store } = seat({ rows: [], readOnly: true });
    await screen.findByRole("region", { name: "No chats yet" });
    hold(store, passage);
    expect(tray().getByText("You can send it once a chat can be started.")).toBeTruthy();
    expect(screen.queryByText(/Start a chat to send/)).toBeNull();
  });

  it("counts what is held in the rows' own words", () => {
    expect(heldWords([passage])).toBe("1 passage");
    expect(heldWords([passage, { ...passage, anchor: "gate" }])).toBe("2 passages");
    expect(heldWords([file])).toBe("1 file");
    expect(heldWords([file, { ...file, id: "f2" }])).toBe("2 files");
    expect(heldWords([file, passage])).toBe("2 attachments");
  });

  it("says a way forward that exists for the reader's role and the chats there are", () => {
    const ways = { count: 2, mayStart: true, paused: false, writes: true, listed: true };
    expect(nextWords(ways)).toBe("Start a new chat to send them.");
    expect(nextWords({ ...ways, listed: false })).toBe("Start a chat to send them.");
    expect(nextWords({ ...ways, mayStart: false })).toBe(
      "They wait for a new chat, which editors and owners start.",
    );
    expect(nextWords({ ...ways, mayStart: false, paused: true })).toBe(
      "You can send them once a chat can be started.",
    );
    expect(nextWords({ ...ways, mayStart: false, writes: false })).toBe(
      "Your role reads chats and cannot send in them.",
    );
  });
});

describe("the panel's own control", () => {
  const corner = () => bar().getAllByRole("button").at(-1)!;

  it("is Collapse chat in the bar's corner in every view, named in its tooltip too", async () => {
    const { store } = seat();
    await list();
    const collapse = bar().getByRole("button", { name: "Collapse chat" });
    expect(corner()).toBe(collapse);
    expect(collapse.getAttribute("title")).toBe("Collapse chat");
    expect(collapse.hasAttribute("data-chat-collapse")).toBe(true);
    fireEvent.click(bar().getByRole("button", { name: "New chat" }));
    expect(corner().getAttribute("aria-label")).toBe("Collapse chat");
    act(() => store.set(roomSnapshotAtom, room(idle)));
    await screen.findByRole("log");
    expect(corner().getAttribute("aria-label")).toBe("Collapse chat");
  });

  it("is Close chat in the same corner of the narrow screen's sheet", async () => {
    const { store } = seat({ sheet: true });
    await list();
    expect(corner().getAttribute("aria-label")).toBe("Close chat");
    expect(bar().queryByRole("button", { name: "Collapse chat" })).toBeNull();
    act(() => store.set(roomSnapshotAtom, room(idle)));
    await screen.findByRole("log");
    fireEvent.click(corner());
    expect(store.get(chatSheetOpenAtom)).toBe(false);
  });
});

describe("a follower's own choice of chat", () => {
  it("ends the follow from every control that changes the chat on screen", async () => {
    const stop = vi.fn(() => true);
    const unwatch = watchFollowInput(stop);
    const mentions = [working, waiting, ended].map((row, at) => mention(row, 1, ["Eli"], at));
    const { store } = seat({ mentions });
    await list();
    const pressed = (control: HTMLElement) => {
      stop.mockClear();
      fireEvent.click(control);
      return stop.mock.calls.length;
    };
    expect(pressed(rowOf(idle))).toBe(1);
    act(() => store.set(roomSnapshotAtom, room(idle)));
    await screen.findByRole("log");
    const lines = () => within(screen.getByRole("list", { name: "Chats that mention you" }));
    expect(pressed(lines().getByRole("button", { name: "1 more chat mentions you" }))).toBe(1);
    act(() => store.set(roomSnapshotAtom, room(idle)));
    await screen.findByRole("log");
    expect(pressed(lines().getAllByRole("button")[0])).toBe(1);
    expect(pressed(bar().getByRole("button", { name: /^Back to chats/ }))).toBe(1);
    expect(pressed(bar().getByRole("button", { name: "New chat" }))).toBe(1);
    unwatch();
  });
});
