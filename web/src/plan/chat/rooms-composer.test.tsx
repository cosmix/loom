import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { beforeAll, expect, it, vi } from "vitest";

import docFixture from "@/plan/api/fixtures/files-doc.json";
import treeFixture from "@/plan/api/fixtures/files-tree.json";
import hello from "@/plan/api/fixtures/hello.json";
import { checklistViewSchema } from "@/plan/api/schema";
import { fileTreeSchema } from "@/plan/api/schema-files";
import type { RoomSnapshot } from "@/plan/api/schema-rooms";
import { treeAtom } from "@/plan/files/atoms";
import { featureRolesAtom, roleFeatureAtom } from "@/plan/members/role-atoms";
import {
  planSocketAtom,
  projectAtom,
  serverInfoAtom,
  stoppingAtom,
  youAtom,
} from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";
import { draftAtom } from "./drafts";
import { ChatPanel } from "./panel";
import { installPanelLifecycle, storeFor } from "./panel-test-kit";
import { roomSnapshotAtom } from "./room-model";
import { roomLobbyAtom } from "./room-panel-state";
import roomCss from "./room.css?raw";
import { screenAtom } from "./screen";
import { viewedDocumentAtom } from "./viewed-document";

// Cached before the tests run so a lazy boundary resolves on the next microtask.
beforeAll(async () => {
  await import("./room-content");
});

const at = "2026-12-03T09:00:00Z";
const dana = { id: "dana", display_name: "Dana", email: "dana@example.test" };
const priya = { id: "priya", display_name: "Priya", email: "priya@example.test" };
const room: RoomSnapshot = {
  chat: {
    id: "room",
    feature: "demo",
    name: "Section 5",
    offer: null,
    state: "working",
    people: [dana, priya],
    started_by: dana,
    started_at: at,
    last_message_at: at,
    last_message: null,
    ended_by: null,
    ended_at: null,
  },
  // Priya has written here, so Dana's untagged words are talk between people.
  messages: [
    {
      chat: "room",
      id: "hello",
      seq: 1,
      author: priya,
      text: "Morning",
      attachments: [],
      to_claude: false,
      note: null,
      state: "posted",
      turn: null,
      at,
    },
  ],
  queue: [],
  turns: [],
  prompts: [],
  returned: [],
};

installPanelLifecycle();

/** Dana, an editor of demo, on a hosted server. */
function hostedStore() {
  const store = storeFor();
  const server = store.get(serverInfoAtom);
  if (!server) throw new Error("Missing test server info");
  store.set(serverInfoAtom, {
    ...server,
    hosted: { open: false, may_create: false, needs_nickname: false, email_identifies: true },
  });
  store.set(youAtom, { public_id: dana.id, name: dana.display_name, person: dana });
  store.set(roleFeatureAtom, "demo");
  store.set(featureRolesAtom, new Map([["demo", "editor"]]));
  const fake = fakePlanSocket();
  store.set(planSocketAtom, fake.socket);
  return { store, fake };
}

async function openPanel(store: ReturnType<typeof storeFor>) {
  render(
    <Provider store={store}>
      <MemoryRouter initialEntries={["/f/demo"]}>
        <ChatPanel />
      </MemoryRouter>
    </Provider>,
  );
  const panel = within(screen.getByRole("complementary", { name: "Chat" }));
  // The room's composer is a lazy chunk, so it arrives after the first render.
  const box = await panel.findByRole<HTMLTextAreaElement>("textbox", { name: "Message" });
  return { panel, box };
}

async function mount(snapshot = room) {
  const { store, fake } = hostedStore();
  store.set(roomSnapshotAtom, snapshot);
  return { store, fake, ...(await openPanel(store)) };
}

it("puts a suggested prompt in the new chat's box, focused, and sends no chat command", async () => {
  const { store, fake } = hostedStore();
  const checklist = checklistViewSchema.parse(hello.checklists[0]);
  store.set(projectAtom, {
    checklists: [{ ...checklist, feature: "demo" }],
    standalone: [],
    moves: [],
  });
  store.set(screenAtom, { feature: "demo", plan: null });
  store.set(roomLobbyAtom, "new");
  const { panel, box } = await openPanel(store);
  // After the mount: the panel writes the route's own page into the atom as it renders.
  act(() => store.set(viewedDocumentAtom, { kind: "section", path: null, name: "page" }));
  const before = fake.sent.length;

  const prompt = "What does this section decide?";
  fireEvent.click(panel.getByRole("button", { name: prompt }));

  await waitFor(() => expect(box.value).toBe(prompt));
  await waitFor(() => expect(document.activeElement).toBe(box));
  expect(fake.sent.slice(before).filter((message) => message.type === "chat")).toEqual([]);
  expect(store.get(draftAtom).text).toBe("");
});

it("posts the picked person's id without addressing Claude", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => Response.json({ people: [dana, priya] })),
  );
  const { fake, box } = await mount();
  fireEvent.change(box, { target: { value: "Hello @" } });
  fireEvent.click(await screen.findByRole("option", { name: /Priya.*priya@example.test/ }));
  fireEvent.keyDown(box, { key: "Enter" });

  const post = fake.sent.find((message) => message.type === "chat" && message.command === "post");
  expect(post).toMatchObject({ text: "Hello @Priya ", mentions: ["priya"] });
  if (!post) throw new Error("Post was not sent");
  // The words alone say whom a message addresses: the command carries no flag for Claude.
  expect(post).not.toHaveProperty("to_claude");
  fake.receive({
    type: "chat",
    frame: "room",
    room: "accepted",
    chat: "room",
    client_id: post.client_id,
    id: "posted",
  });
});

it("throttles typing and shows up to three names, then Several people, in the polite live region", async () => {
  const { fake, box } = await mount();
  const now = vi.spyOn(Date, "now").mockReturnValue(0);
  fireEvent.change(box, { target: { value: "H" } });
  now.mockReturnValue(1999);
  fireEvent.change(box, { target: { value: "Hi" } });
  now.mockReturnValue(2000);
  fireEvent.change(box, { target: { value: "Hi!" } });
  expect(
    fake.sent.filter((message) => message.type === "chat" && message.command === "typing"),
  ).toHaveLength(2);

  for (const [names, several, label] of [
    [["Dana"], false, "Dana is typing"],
    [["Dana", "Priya"], false, "Dana and Priya are typing"],
    [["Dana", "Priya", "Cass"], false, "Dana, Priya, and Cass are typing"],
    [["Dana", "Priya", "Cass"], true, "Several people are typing"],
    [["Dana", "Priya", "Cass", "Vic"], false, "Several people are typing"],
  ] as const) {
    fake.receive({
      type: "chat",
      frame: "room",
      room: "typing",
      chat: "room",
      names: [...names],
      several,
    });
    expect(screen.getByText(label).closest('[aria-live="polite"]')).toBeTruthy();
  }
});

it("offers Withdraw only on the editor's own queued message", async () => {
  const { fake, panel } = await mount({
    ...room,
    queue: [
      { id: "mine", author: dana, first_line: "My request", waiting_for_claude: true },
      { id: "theirs", author: priya, first_line: "Priya's request", waiting_for_claude: false },
    ],
  });
  const queue = within(panel.getByRole("region", { name: "Queued messages" }));
  const [mine, theirs] = queue.getAllByRole("listitem");
  expect(within(mine).getByText("Waiting for Claude to be free")).toBeTruthy();
  expect(within(theirs).queryByText("Waiting for Claude to be free")).toBeNull();
  expect(within(theirs).queryByRole("button", { name: "Withdraw" })).toBeNull();
  fireEvent.click(within(mine).getByRole("button", { name: "Withdraw" }));
  expect(fake.sent).toContainEqual(
    expect.objectContaining({
      command: "withdraw",
      chat: room.chat.id,
      queue_id: "mine",
    }),
  );
});

it("hides Withdraw on a commenter's own queued message after a role change", async () => {
  const { store, panel } = await mount({
    ...room,
    queue: [{ id: "mine", author: dana, first_line: "My request", waiting_for_claude: false }],
  });
  const queue = within(panel.getByRole("region", { name: "Queued messages" }));
  expect(queue.getByRole("button", { name: "Withdraw" })).toBeTruthy();
  act(() => store.set(featureRolesAtom, new Map([["demo", "commenter"]])));
  expect(queue.getByText("My request")).toBeTruthy();
  expect(queue.queryByRole("button", { name: "Withdraw" })).toBeNull();
});

it("refills each returned message once and only for its author", async () => {
  const { store, fake, box, panel } = await mount();
  fireEvent.change(box, { target: { value: "draft" } });
  fireEvent.click(panel.getByRole("button", { name: "Stop for everyone" }));
  expect(fake.sent).toContainEqual(expect.objectContaining({ command: "interrupt", chat: "room" }));
  const returned = [
    { person: dana.id, message: "mine", text: "My queued text" },
    { person: priya.id, message: "theirs", text: "Priya's queued text" },
  ];
  fake.receive({ type: "chat", frame: "room", room: "returned", chat: "room", texts: returned });
  act(() => store.set(roomSnapshotAtom, { ...room, returned }));
  expect(box.value).toBe("draft\n\nMy queued text");
  expect(panel.getByRole("log").textContent).not.toContain("My queued text");
});

it("draws Stop for everyone among the box's tools right before Send", async () => {
  const { panel } = await mount();
  const stop = panel.getByRole("button", { name: "Stop for everyone" });
  const tools = stop.closest(".chat-room-tools");
  expect(tools).not.toBeNull();
  expect(stop.getAttribute("data-shape")).toBe("pill");
  expect(stop.textContent).toBe("Stop");
  const names = within(tools as HTMLElement)
    .getAllByRole("button")
    .map((button) => button.getAttribute("aria-label") ?? button.textContent);
  expect(names.slice(-2)).toEqual(["Stop for everyone", "Send"]);
  expect(panel.getAllByRole("button", { name: "Stop for everyone" })).toHaveLength(1);
});

it("keeps Stop for everyone above the box's place for a reader with no composer", async () => {
  const { store, panel } = await mount();
  act(() => store.set(featureRolesAtom, new Map([["demo", "viewer"]])));
  const stop = panel.getByRole("button", { name: "Stop for everyone" });
  expect(stop.closest(".chat-room-tools")).toBeNull();
  expect(stop.closest(".chat-room-controls")).not.toBeNull();
});

it("refuses only messages addressed to Claude while the room wraps up", async () => {
  const { fake, box, panel } = await mount({
    ...room,
    chat: { ...room.chat, state: "wrapping_up" },
  });
  const posts = () =>
    fake.sent.filter((message) => message.type === "chat" && message.command === "post");
  fireEvent.change(box, { target: { value: "Keep these @claude words" } });
  fireEvent.keyDown(box, { key: "Enter" });
  expect(panel.getByText("This chat is ending")).toBeTruthy();
  expect(box.value).toBe("Keep these @claude words");
  expect(posts()).toHaveLength(0);
  expect(
    fake.sent.filter((message) => message.type === "chat" && message.command === "typing"),
  ).toHaveLength(1);

  fireEvent.change(box, { target: { value: "Thanks everyone" } });
  expect(panel.queryByText("This chat is ending")).toBeNull();
  fireEvent.keyDown(box, { key: "Enter" });
  expect(posts()).toEqual([expect.objectContaining({ text: "Thanks everyone", mentions: [] })]);
});

const PLACEHOLDER = "Message everyone here. @claude asks Claude, @name mentions a person";

it("has no to Claude switch and one placeholder among people, whoever writes", async () => {
  const { store, panel, box } = await mount();
  expect(panel.queryByRole("switch")).toBeNull();
  expect(panel.queryByRole("checkbox")).toBeNull();
  expect(box.placeholder).toBe(PLACEHOLDER);
  fireEvent.change(box, { target: { value: "@claude tidy section 3" } });
  expect(box.placeholder).toBe(PLACEHOLDER);
  act(() => store.set(featureRolesAtom, new Map([["demo", "commenter"]])));
  expect(box.placeholder).toBe(PLACEHOLDER);
});

const WILL_ANSWER = "Claude will answer in this chat";

it("shows among people that Claude will answer only while the words say @claude", async () => {
  const { panel, box } = await mount();
  fireEvent.change(box, { target: { value: "Thanks everyone" } });
  expect(panel.getByRole("button", { name: "Send" })).toBeTruthy();
  expect(panel.queryByText(WILL_ANSWER)).toBeNull();

  fireEvent.change(box, { target: { value: "@claude tidy section 3" } });
  expect(panel.getByRole("button", { name: "Ask Claude" })).toBeTruthy();
  expect(panel.queryByRole("button", { name: "Send" })).toBeNull();
  const line = panel.getByText(WILL_ANSWER);
  expect(line.closest('[aria-live="polite"]')).toBeTruthy();
  expect(box.getAttribute("aria-describedby")).toBe(line.closest("p")?.id);

  // A name that only starts with it, or an address, is not Claude.
  for (const text of ["@claudette tidy section 3", "write to me@claude.example"]) {
    fireEvent.change(box, { target: { value: text } });
    expect(panel.getByRole("button", { name: "Send" })).toBeTruthy();
    expect(panel.queryByText(WILL_ANSWER)).toBeNull();
  }
  fireEvent.change(box, { target: { value: "/compact" } });
  expect(panel.getByRole("button", { name: "Ask Claude" })).toBeTruthy();
});

const TO_CLAUDE = "Message Claude. @name writes to a person instead";

it("asks Claude without @claude while nobody else has written in the chat", async () => {
  const { fake, panel, box } = await mount({ ...room, messages: [] });
  expect(box.placeholder).toBe(TO_CLAUDE);
  fireEvent.change(box, { target: { value: "tidy section 3" } });
  expect(panel.getByRole("button", { name: "Ask Claude" })).toBeTruthy();
  expect(panel.getByText(WILL_ANSWER)).toBeTruthy();

  // Naming a person turns the same draft into talk between people.
  fireEvent.change(box, { target: { value: "@Priya tidy section 3" } });
  expect(panel.getByRole("button", { name: "Send" })).toBeTruthy();
  expect(panel.queryByText(WILL_ANSWER)).toBeNull();

  fireEvent.change(box, { target: { value: "tidy section 3" } });
  fireEvent.keyDown(box, { key: "Enter" });
  const post = fake.sent.find((message) => message.type === "chat" && message.command === "post");
  expect(post).toMatchObject({ chat: "room", text: "tidy section 3" });
});

it("asks Claude without @claude right after the writer's own request, until someone else writes", async () => {
  const mine = { ...room.messages[0], id: "ask", seq: 2, author: dana, to_claude: true };
  const { store, panel, box } = await mount({ ...room, messages: [...room.messages, mine] });
  fireEvent.change(box, { target: { value: "and make it shorter" } });
  expect(panel.getByRole("button", { name: "Ask Claude" })).toBeTruthy();
  const theirs = { ...room.messages[0], id: "wait", seq: 3 };
  act(() => store.set(roomSnapshotAtom, { ...room, messages: [...room.messages, mine, theirs] }));
  expect(panel.getByRole("button", { name: "Send" })).toBeTruthy();
  expect(panel.queryByText(WILL_ANSWER)).toBeNull();
});

it("never tells a commenter that Claude will answer", async () => {
  const { store, panel, box } = await mount();
  act(() => store.set(featureRolesAtom, new Map([["demo", "commenter"]])));
  fireEvent.change(box, { target: { value: "@claude tidy section 3" } });
  expect(panel.getByRole("button", { name: "Send" })).toBeTruthy();
  expect(panel.queryByText(WILL_ANSWER)).toBeNull();
});

it("posts a message that says @claude without a flag: the server reads the words", async () => {
  const { fake, box } = await mount();
  fireEvent.change(box, { target: { value: "@claude tidy section 3" } });
  fireEvent.keyDown(box, { key: "Enter" });
  const post = fake.sent.find((message) => message.type === "chat" && message.command === "post");
  expect(post).toMatchObject({ chat: "room", text: "@claude tidy section 3" });
  expect(post).not.toHaveProperty("to_claude");
});

it("labels Send and names the keys in the foot once the message can go", async () => {
  const { panel, box } = await mount();
  const send = panel.getByRole("button", { name: "Send" });
  expect(send.textContent).toBe("Send");
  expect(panel.getByText("Write a message or attach a passage")).toBeTruthy();
  fireEvent.change(box, { target: { value: "Hello" } });
  expect(panel.getByText("Enter to send · Shift+Enter for a new line")).toBeTruthy();
  expect(send.getAttribute("aria-disabled")).not.toBe("true");
});

const NOTE = "Everyone in this chat can open the files you attach";
const upload = { id: "f1", name: "notes.txt", media_type: "text/plain", bytes: 5 };

function openAttachMenu(panel: Awaited<ReturnType<typeof mount>>["panel"]) {
  fireEvent.pointerDown(panel.getByRole("button", { name: "Attach" }), {
    button: 0,
    ctrlKey: false,
  });
}

it("uploads the files picked from this computer and says the chat can open them", async () => {
  const fetchMock = vi.fn<typeof fetch>(async (input) =>
    Response.json(String(input).startsWith("/api/attachments") ? upload : { people: [] }),
  );
  vi.stubGlobal("fetch", fetchMock);
  const { store, panel } = await mount();
  expect(panel.queryByText(NOTE)).toBeNull();
  openAttachMenu(panel);
  const choice = await screen.findByRole("menuitem", { name: "Upload from your computer" });
  const picker = document.querySelector<HTMLInputElement>('input[type="file"]');
  if (!picker) throw new Error("Missing file input");
  const opened = vi.spyOn(picker, "click").mockImplementation(() => {});
  fireEvent.click(choice);
  expect(opened).toHaveBeenCalledTimes(1);
  expect(picker.accept).toContain("application/pdf");
  expect(picker.multiple).toBe(true);

  const file = new File(["hello"], "notes.txt", { type: "text/plain" });
  fireEvent.change(picker, { target: { files: [file] } });
  await waitFor(() =>
    expect(store.get(draftAtom).attachments).toEqual([{ kind: "file", ...upload }]),
  );
  expect(String(fetchMock.mock.calls.at(-1)?.[0])).toBe("/api/attachments?name=notes.txt");
  const pending = within(panel.getByRole("group", { name: "Pending attachments" }));
  expect(pending.getByText("notes.txt")).toBeTruthy();
  expect(panel.getByText(NOTE)).toBeTruthy();
});

it("refuses a file over the upload limit before sending it", async () => {
  const fetchMock = vi.fn<typeof fetch>(async () => Response.json({ people: [] }));
  vi.stubGlobal("fetch", fetchMock);
  const { store, panel } = await mount();
  const picker = document.querySelector<HTMLInputElement>('input[type="file"]');
  if (!picker) throw new Error("Missing file input");
  const big = new File(["x"], "big.pdf", { type: "application/pdf" });
  Object.defineProperty(big, "size", { value: 10 * 1024 * 1024 + 1 });
  fireEvent.change(picker, { target: { files: [big] } });
  expect(await panel.findByText("big.pdf is over the 10 MiB limit.")).toBeTruthy();
  expect(store.get(draftAtom).attachments).toEqual([]);
  expect(fetchMock.mock.calls.some(([url]) => String(url).startsWith("/api/attachments"))).toBe(
    false,
  );
});

it("attaches a project document picked from the searchable list", async () => {
  const fetchMock = vi.fn<typeof fetch>(async (input) =>
    Response.json(String(input).startsWith("/api/doc") ? docFixture : { people: [] }),
  );
  vi.stubGlobal("fetch", fetchMock);
  const { store, panel } = await mount();
  act(() => store.set(treeAtom, fileTreeSchema.parse(treeFixture)));
  openAttachMenu(panel);
  fireEvent.click(await screen.findByRole("menuitem", { name: "Attach a project document" }));

  const picker = within(await screen.findByRole("dialog", { name: "Attach a project document" }));
  const list = within(picker.getByRole("list", { name: "Project documents" }));
  expect(list.getAllByRole("button").length).toBeGreaterThan(1);
  const search = picker.getByRole("searchbox", { name: "Search project documents" });
  fireEvent.change(search, { target: { value: "no such document" } });
  expect(list.queryAllByRole("button")).toEqual([]);
  expect(picker.getByText("No document matches “no such document”.")).toBeTruthy();
  fireEvent.change(search, { target: { value: "notes" } });
  const [match] = list.getAllByRole("button");
  expect(list.getAllByRole("button")).toHaveLength(1);
  expect(match.textContent).toContain("doc/notes.md");

  fireEvent.click(match);
  await waitFor(() => expect(store.get(draftAtom).attachments).toHaveLength(1));
  expect(String(fetchMock.mock.calls.at(-1)?.[0])).toContain("/api/doc?path=");
  expect(store.get(draftAtom).attachments[0].kind).toBe("source");
  await waitFor(() =>
    expect(screen.queryByRole("dialog", { name: "Attach a project document" })).toBeNull(),
  );
  // A document is no upload: nothing new is shared with the chat's people.
  expect(panel.queryByText(NOTE)).toBeNull();
});

it("drops a document still loading when the picker is closed, and adds no chip", async () => {
  let finish: (response: Response) => void = () => {};
  const slow = new Promise<Response>((resolve) => {
    finish = resolve;
  });
  const fetchMock = vi.fn<typeof fetch>((input) =>
    String(input).startsWith("/api/doc") ? slow : Promise.resolve(Response.json({ people: [] })),
  );
  vi.stubGlobal("fetch", fetchMock);
  const { store, panel } = await mount();
  act(() => store.set(treeAtom, fileTreeSchema.parse(treeFixture)));
  openAttachMenu(panel);
  fireEvent.click(await screen.findByRole("menuitem", { name: "Attach a project document" }));
  const picker = within(await screen.findByRole("dialog", { name: "Attach a project document" }));
  fireEvent.change(picker.getByRole("searchbox", { name: "Search project documents" }), {
    target: { value: "notes" },
  });
  fireEvent.click(
    within(picker.getByRole("list", { name: "Project documents" })).getAllByRole("button")[0],
  );
  await waitFor(() =>
    expect(fetchMock.mock.calls.some(([url]) => String(url).startsWith("/api/doc"))).toBe(true),
  );

  fireEvent.keyDown(picker.getByRole("searchbox", { name: "Search project documents" }), {
    key: "Escape",
  });
  await waitFor(() =>
    expect(screen.queryByRole("dialog", { name: "Attach a project document" })).toBeNull(),
  );
  const signal = fetchMock.mock.calls.find(([url]) => String(url).startsWith("/api/doc"))?.[1]
    ?.signal;
  expect(signal?.aborted).toBe(true);
  await act(async () => {
    finish(Response.json(docFixture));
    await slow;
  });
  expect(store.get(draftAtom).attachments).toEqual([]);
});

it("tells a commenter why the upload choice is off and keeps the document choice", async () => {
  const { store, panel } = await mount();
  act(() => store.set(featureRolesAtom, new Map([["demo", "commenter"]])));
  openAttachMenu(panel);
  const choice = await screen.findByRole("menuitem", { name: "Upload from your computer" });
  expect(choice.getAttribute("aria-disabled")).toBe("true");
  expect(choice.textContent).toContain("Editors and owners can upload files");
  const documents = screen.getByRole("menuitem", { name: "Attach a project document" });
  expect(documents.getAttribute("aria-disabled")).not.toBe("true");
});

it("tells an editor the planner is restarting, not that a role is missing, when uploads are off", async () => {
  const { store, panel } = await mount();
  act(() => store.set(stoppingAtom, true));
  openAttachMenu(panel);
  const choice = await screen.findByRole("menuitem", { name: "Upload from your computer" });
  expect(choice.getAttribute("aria-disabled")).toBe("true");
  expect(choice.textContent).toContain("The planner is restarting");
  expect(choice.textContent).not.toContain("Editors and owners");
});

it("keeps the composer box from being a container, so the fixed mention list is placed in the viewport", () => {
  // A container is the containing block of position: fixed descendants (spine.css says so too).
  // The mention list sits inside the box, so only the tools row, which holds no list, may be one.
  const declarations = (selector: string) =>
    [...roomCss.matchAll(/^(\.[^{}\n]*)\{([^}]*)\}/gm)]
      .filter((rule) => rule[1].includes(selector))
      .map((rule) => rule[2])
      .join("\n");
  expect(declarations(".chat-room-box")).not.toMatch(/container(-type|-name)?\s*:/);
  expect(declarations(".chat-room-tools")).toMatch(/container:\s*chat-room-tools \/ inline-size/);
  expect(roomCss).toContain("@container chat-room-tools (");
  expect(roomCss).not.toContain("@container chat-room-box");
});
