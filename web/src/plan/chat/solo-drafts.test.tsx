import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { beforeAll, expect, it, vi } from "vitest";

import fixture from "@/plan/api/fixtures/chat-snapshot.json";
import docFixture from "@/plan/api/fixtures/files-doc.json";
import hello from "@/plan/api/fixtures/hello.json";
import { checklistViewSchema } from "@/plan/api/schema";
import { chatSnapshotSchema, type ChatFrame } from "@/plan/api/schema-chat";
import type { ChatRow } from "@/plan/api/schema-rooms";
import { discussFindings } from "@/plan/findings-chat/discuss";
import {
  authoringAtom,
  planSocketAtom,
  projectAtom,
  serverInfoAtom,
  youAtom,
} from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";
import { draftAtom } from "./drafts";
import { applyChatFrame } from "./model";
import { offerErrorAtom } from "./offer-error";
import { createOfferStarter } from "./offer-flow";
import { ChatPanel, ChatRegistrations } from "./panel";
import { installPanelLifecycle, storeFor } from "./panel-test-kit";
import { roomDraft, roomDraftsAtom } from "./room-drafts";
import { roomOf } from "./room-test-kit";

// Cached before the tests run so a lazy boundary resolves on the next microtask.
beforeAll(async () => {
  await import("./room-content");
});

installPanelLifecycle();

type Store = ReturnType<typeof storeFor>;
type Fake = ReturnType<typeof fakePlanSocket>;

const FEATURE = "alpha";
const AT = "2026-12-03T09:00:00Z";
const LOCAL = { id: "local", display_name: "Ada" };
const DANA = { public_id: "dana-browser", name: "Dana" };

function chatRow(id: string, name: string, state: ChatRow["state"]): ChatRow {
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
    ended_by: null,
    ended_at: null,
  };
}

const WORKING = chatRow("chat-working", "Tidy section 2", "working");
const OTHER = chatRow("chat-other", "Review the ports", "idle");

/** A solo store: no hosted view, a reader with no person. `project` keeps its stored drafts. */
function soloStore(project?: string, holder: typeof DANA = hello.you) {
  const store = storeFor();
  const server = store.get(serverInfoAtom)!;
  const project_key = project ?? server.project_key;
  store.set(serverInfoAtom, { ...server, project_key, hosted: undefined, read_only: [] });
  store.set(youAtom, { ...hello.you, person: null });
  store.set(authoringAtom, { holder: { ...holder, away_since: null, frees_at: null } });
  const checklists = hello.checklists.map((item) => checklistViewSchema.parse(item));
  const features = checklists.map((checklist) => ({ ...checklist, feature: FEATURE }));
  store.set(projectAtom, { checklists: features, standalone: [], moves: [] });
  return store;
}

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

/** Opens `row` from the list and applies its room snapshot, with no turns of its own. */
async function openChat(store: Store, row: ChatRow) {
  fireEvent.click(await screen.findByRole("button", { name: new RegExp(row.name) }));
  const room = { ...roomOf(row.id, FEATURE), chat: row, turns: [] };
  play(store, { frame: "room", room: "snapshot", ...room });
}

const back = async () =>
  fireEvent.click(await screen.findByRole("button", { name: "Back to chats" }));
const box = () => screen.findByRole<HTMLTextAreaElement>("textbox", { name: "Message" });
const posts = (fake: Fake) =>
  fake.sent.filter((sent) => sent.type === "chat" && sent.command === "post");
const draftOf = (store: Store, chat: string | null) =>
  roomDraft(store.get(roomDraftsAtom), { feature: FEATURE, chat });
const chips = () => screen.queryByRole("group", { name: "Pending attachments" });

async function post(text: string) {
  fireEvent.change(await box(), { target: { value: text } });
  fireEvent.click(await screen.findByRole("button", { name: "Send" }));
}

it("a solo composer posts into the open chat, and into a new chat with no chat named", async () => {
  const store = soloStore();
  const fake = seat(store);
  listOf(store, [WORKING]);
  await openChat(store, WORKING);
  expect((await box()).placeholder).toBe("Message Claude");
  await post("ask @dana");
  expect(screen.queryByRole("listbox")).toBeNull();
  expect(screen.queryByRole("button", { name: "Ask Claude" })).toBeNull();

  await back();
  fireEvent.click(await screen.findByRole("button", { name: "New chat" }));
  await post("a second one");
  expect(posts(fake)).toEqual([
    expect.objectContaining({ chat: WORKING.id, text: "ask @dana", mentions: [] }),
    expect.objectContaining({ chat: null, feature: FEATURE, text: "a second one" }),
  ]);
});

it("a read-only solo browser's box is off, says who holds authoring and posts nothing", async () => {
  const store = soloStore(undefined, DANA);
  const fake = seat(store);
  listOf(store, [WORKING]);
  await openChat(store, WORKING);
  const input = await box();
  expect(input.disabled).toBe(true);
  const attach = screen.getByRole("button", { name: "Attach" });
  expect(attach.getAttribute("aria-disabled")).toBe("true");
  expect(attach.hasAttribute("disabled")).toBe(false);
  expect(await screen.findByText("Dana holds authoring")).toBeTruthy();
  const described = attach.getAttribute("aria-describedby")?.split(" ") ?? [];
  expect(described.map((id) => document.getElementById(id)?.textContent)).toContain(
    "Dana holds authoring",
  );
  fireEvent.pointerDown(attach, { button: 0, ctrlKey: false });
  fireEvent.click(attach);
  expect(screen.queryByRole("menu")).toBeNull();
  fireEvent.keyDown(input, { key: "Enter" });
  fireEvent.click(screen.getByRole("button", { name: "Send" }));
  expect(posts(fake)).toEqual([]);
});

const suggestion = {
  type: "review" as const,
  kind: "suggestion" as const,
  id: "sg-1",
  from: "Sam",
  passage: {
    path: "doc/product/section_02.md",
    anchor: "port",
    text: "Old port text.",
    lines: null,
    stage: null,
    summary_sentence: null,
  },
  note: "Clarify this port",
};
const REQUEST = "Sam asks: Clarify this port";

/** Holds the document fetch until `arrive` is called. */
function slowDocument() {
  let arrive: () => void = () => {};
  const gate = new Promise<void>((resolve) => (arrive = resolve));
  const document = { ...docFixture, text: "# Port\n\nOld port text.\n" };
  vi.stubGlobal(
    "fetch",
    vi.fn(async (input: RequestInfo | URL) => {
      if (!String(input).startsWith("/api/doc")) return Response.json({ people: [] });
      await gate;
      return Response.json(document);
    }),
  );
  return () => arrive();
}

it("an attachment stays with the chat it was added in", async () => {
  const arrive = slowDocument();
  const store = soloStore();
  const fake = seat(store);
  listOf(store, [WORKING, OTHER]);
  await openChat(store, WORKING);
  await box();
  fake.receive(suggestion);
  fireEvent.click(await screen.findByRole("button", { name: "Attach", description: "" }));
  await back();
  await openChat(store, OTHER);
  await box();
  await act(async () => {
    arrive();
  });
  await waitFor(() => expect(draftOf(store, WORKING.id).attachments).toHaveLength(1));
  expect(chips()).toBeNull();
  await post("about something else");
  expect(posts(fake)).toEqual([expect.objectContaining({ chat: OTHER.id, attachments: [] })]);

  // The same storage in a fresh page: the first chat still holds its words and its attachment.
  const project = store.get(serverInfoAtom)!.project_key;
  cleanup();
  const reloaded = soloStore(project);
  const second = seat(reloaded);
  listOf(reloaded, [WORKING, OTHER]);
  await openChat(reloaded, WORKING);
  expect((await box()).value).toBe(REQUEST);
  expect(within(chips()!).getByText(/Old port text/)).toBeTruthy();
  fireEvent.click(await screen.findByRole("button", { name: "Send" }));
  expect(posts(second)).toEqual([
    expect.objectContaining({
      chat: WORKING.id,
      attachments: [expect.objectContaining({ quote: "Old port text." })],
    }),
  ]);
});

it("a new solo chat shows its prompts while another chat works", async () => {
  const store = soloStore();
  seat(store, `/f/${FEATURE}/product`);
  listOf(store, [WORKING]);
  fireEvent.click(await screen.findByRole("button", { name: "New chat" }));
  const prompt = "What are the main decisions here?";
  fireEvent.click(await screen.findByRole("button", { name: prompt }));
  expect((await box()).value).toBe(prompt);
  expect(draftOf(store, null).text).toBe(prompt);
  expect(draftOf(store, WORKING.id).text).toBe("");

  await back();
  await openChat(store, WORKING);
  expect((await box()).value).toBe("");
});

/** A live session that is no room, whose home is the plan `other-plan`. */
function sessionElsewhere() {
  const snapshot = chatSnapshotSchema.parse(fixture);
  const session = { ...snapshot.session!, state: "idle", feature: null, plan: "other-plan" };
  return { frame: "session_snapshot", session_id: session.id, snapshot: { ...snapshot, session } };
}

const scope = { feature: FEATURE, ids: ["F-1"], group: null, label: "F-1" };

it("a solo attach on a feature is not refused for a session elsewhere", async () => {
  const store = soloStore();
  seat(store);
  play(store, sessionElsewhere());
  listOf(store, [WORKING]);
  await screen.findByRole("list", { name: "Feature chats" });
  act(() => discussFindings(store, scope));
  expect(store.get(offerErrorAtom)).toBeNull();
  await box();
  expect(within(chips()!).getByText(/F-1/)).toBeTruthy();
  expect(draftOf(store, null).attachments).toEqual([{ kind: "findings", ...scope }]);

  // Off the feature the chip would go to a session that is no room: refused, and so is a start.
  cleanup();
  const fake = seat(store, "/plans/x");
  const refusal = /^Finish the session in other-plan first\.$/;
  act(() => discussFindings(store, scope));
  expect(store.get(offerErrorAtom)).toMatch(refusal);
  expect(store.get(draftAtom).attachments).toEqual([]);
  store.set(offerErrorAtom, null);
  const starter = createOfferStarter(store);
  await act(() => starter.start("draft_all"));
  expect(store.get(offerErrorAtom)).toMatch(refusal);
  expect(fake.sent.filter((sent) => sent.type === "chat" && sent.command === "start")).toEqual([]);
});
