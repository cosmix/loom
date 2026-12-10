import { act, cleanup, renderHook } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { createElement, type ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { ChatRow, MessageView } from "@/plan/api/schema-rooms";
import { sourceAttachment } from "@/plan/attachments/source-attachment";
import { authoringAtom, connectionAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";
import { fetchContext } from "./composer-hooks";
import type { ChatAttachment } from "@/plan/attachments";
import { roomDraft, roomDraftsAtom, type RoomTarget } from "./room-drafts";
import { roomSnapshotAtom } from "./room-model";
import { sendRoomPost } from "./room-posts";
import { useRoomSend } from "./room-send";
import { viewedDocumentAtom } from "./viewed-document";

vi.mock("./room-posts", async (importOriginal) => ({
  ...(await importOriginal<typeof import("./room-posts")>()),
  sendRoomPost: vi.fn(),
}));

vi.mock("./composer-hooks", async (importOriginal) => ({
  ...(await importOriginal<typeof import("./composer-hooks")>()),
  fetchContext: vi.fn(),
}));

const me = { public_id: "me", name: "Me" };
const target: RoomTarget = { feature: "plan", chat: "chat-1" };
const chat: ChatRow = {
  id: "chat-1",
  feature: "plan",
  name: "Chat",
  offer: null,
  state: "idle",
  people: [],
  started_by: { id: "me", display_name: "Me" },
  started_at: "2026-01-01T00:00:00Z",
  last_message_at: null,
  last_message: null,
  ended_by: null,
  ended_at: null,
};

/** A message in the room: by someone else and for the people, unless `over` says otherwise. */
function said(id: string, over: Partial<MessageView> = {}): MessageView {
  return {
    chat: chat.id,
    id,
    seq: 1,
    author: { id: "priya", display_name: "Priya" },
    text: "Morning",
    attachments: [],
    to_claude: false,
    note: null,
    state: "posted",
    turn: null,
    at: chat.started_at,
    ...over,
  };
}

const mine = { author: { id: "me", display_name: "Me" } };

/**
 * A hosted store with `text` typed into the room draft. `messages` is what the open room holds:
 * by default one from someone else, so untagged words are talk between people.
 */
function roomStore(text: string, messages: MessageView[] = [said("hello")]) {
  const store = createStore();
  store.set(serverInfoAtom, {
    project: "p",
    project_key: "room-send",
    port: 1,
    remote: false,
    stopping: false,
    read_only: [],
    hosted: { open: true, may_create: true, needs_nickname: false, email_identifies: false },
    you: me,
  });
  store.set(youAtom, me);
  store.set(connectionAtom, { phase: "open", everOpen: true, lastMessageAt: null });
  store.set(roomDraftsAtom, target, () => ({ text, mentions: [] }));
  store.set(roomSnapshotAtom, {
    chat,
    messages,
    turns: [],
    queue: [],
    prompts: [],
    returned: [],
  });
  return store;
}

/** Adds `attachments` to the draft of the chat the send is from. */
function attach(store: ReturnType<typeof roomStore>, ...attachments: ChatAttachment[]) {
  store.set(roomDraftsAtom, target, (draft) => ({ ...draft, attachments }));
}

/** Presses send and returns what the one post was sent with. */
async function sendFrom(
  store: ReturnType<typeof roomStore>,
  room: ChatRow | null = chat,
  where: RoomTarget = target,
) {
  const wrapper = ({ children }: { children: ReactNode }) =>
    createElement(Provider, { store }, children);
  const { result } = renderHook(() => useRoomSend(room, where), { wrapper });
  await act(async () => {
    result.current.send();
  });
  expect(sendRoomPost).toHaveBeenCalledTimes(1);
  const [, post, , addressed, shown] = vi.mocked(sendRoomPost).mock.calls[0];
  return { post, addressed, shown };
}

/** Types `text` into the room draft, presses send and returns whether the post addresses Claude. */
async function addressesClaude(text: string): Promise<boolean> {
  return (await sendFrom(roomStore(text))).addressed;
}

describe("room send addressing", () => {
  beforeEach(() => vi.mocked(sendRoomPost).mockClear());
  afterEach(() => cleanup());

  it.each([
    ["@claude hi", true],
    ["thanks @claude.", true],
    ["@claude.com hi", false],
    ["@claudé hi", false],
    ["@claudé hi", false],
    ["é@claude hi", false],
  ])("text %j addresses Claude: %s", async (text, expected) => {
    expect(await addressesClaude(text)).toBe(expected);
  });

  it("sends no to_claude field: the words alone address Claude", async () => {
    const { post } = await sendFrom(roomStore("@claude hi"));
    expect(post).not.toHaveProperty("to_claude");
  });

  it.each<[string, MessageView[], boolean]>([
    ["nobody else has written", [], true],
    ["only the sender has written", [said("a", mine)], true],
    ["the sender just asked Claude", [said("a"), said("b", { ...mine, to_claude: true })], true],
    ["someone else wrote last", [said("a", { ...mine, to_claude: true }), said("b")], false],
    ["the sender last wrote to people", [said("a"), said("b", mine)], false],
    [
      "the other message was returned",
      [said("a", { ...mine, to_claude: true }), said("b", { state: "returned" })],
      true,
    ],
  ])("untagged words when %s address Claude: %s", async (_when, messages, expected) => {
    const { addressed } = await sendFrom(roomStore("and make it shorter", messages));
    expect(addressed).toBe(expected);
  });

  it("untagged words that name a person are for the people, even alone in the chat", async () => {
    const { addressed } = await sendFrom(roomStore("@Priya take a look", []));
    expect(addressed).toBe(false);
  });

  it("untagged words in a chat that wraps up are for the people", async () => {
    const store = roomStore("a note for later", []);
    const { addressed } = await sendFrom(store, { ...chat, state: "wrapping_up" });
    expect(addressed).toBe(false);
  });

  it("untagged words are for the people while Claude is unavailable, and @claude is blocked", async () => {
    const unavailable = (text: string) => {
      const store = roomStore(text, []);
      const info = store.get(serverInfoAtom);
      if (!info) throw new Error("server info is set");
      const read_only = [{ what: "claude" as const, message: "Claude is not available", fix: "" }];
      store.set(serverInfoAtom, { ...info, read_only });
      return store;
    };
    const { addressed } = await sendFrom(unavailable("and make it shorter"));
    expect(addressed).toBe(false);

    vi.mocked(sendRoomPost).mockClear();
    const wrapper = ({ children }: { children: ReactNode }) =>
      createElement(Provider, { store: unavailable("@claude hi") }, children);
    const { result } = renderHook(() => useRoomSend(chat, target), { wrapper });
    expect(result.current.reason).toBe("Claude is not available");
    expect(result.current.withClaude).toBe(false);
  });

  it.each([
    ["Shall we start on section 2?", true],
    ["@Priya shall we start on section 2?", false],
    ["@claude start on section 2", true],
  ])("a chat's first message %j addresses Claude: %s", async (text, expected) => {
    const first: RoomTarget = { feature: "plan", chat: null };
    const store = roomStore("");
    store.set(roomDraftsAtom, first, () => ({ text, mentions: [] }));
    const { post, addressed } = await sendFrom(store, null, first);
    expect(post.chat).toBeNull();
    expect(addressed).toBe(expected);
  });
});

describe("room send attachments", () => {
  beforeEach(() => vi.mocked(sendRoomPost).mockClear());
  afterEach(() => cleanup());

  const file = { id: "f1", name: "notes.txt", media_type: "text/plain", bytes: 5 };
  const passage = {
    kind: "source" as const,
    path: "doc/product/plan/section_01.md",
    anchor: "purpose",
    lines: null,
    stageId: null,
    text: "A quoted passage",
    hash: "sha256:abc",
    thread: "thread-1",
  };

  it("posts an uploaded file by its id, after the documents a thread index names", async () => {
    const store = roomStore("See these");
    attach(store, { kind: "file", ...file }, passage);
    const { post, shown } = await sendFrom(store);
    expect(post.attachments).toEqual([
      expect.objectContaining({ kind: "source", quote: "A quoted passage" }),
      { kind: "file", id: "f1", name: "notes.txt" },
    ]);
    expect(post.threads).toEqual([{ attachment: 0, thread: "thread-1" }]);
    // What the transcript draws until the room's record arrives: the file keeps its name and size.
    expect(shown.map((item) => item.kind)).toEqual(["source", "file"]);
    expect(shown[1].file).toEqual(file);
    expect(roomDraft(store.get(roomDraftsAtom), target).attachments).toEqual([]);
  });

  it("offers the page being read apart from the attachments, and only to Claude", async () => {
    const path = "doc/product/plan/section_05.md";
    vi.mocked(fetchContext).mockResolvedValue(sourceAttachment(path, "The page", { hash: "h" }));
    const reading = (text: string) => {
      const store = roomStore(text);
      store.set(viewedDocumentAtom, { kind: "section", path, name: "section_05" });
      attach(store, passage);
      return store;
    };
    const asked = await sendFrom(reading("@claude what does this mean?"));
    expect(asked.post.viewed).toMatchObject({ kind: "source", path, quote: "The page" });
    expect(asked.post.attachments).toEqual([
      expect.objectContaining({ quote: "A quoted passage" }),
    ]);
    expect(asked.shown.map((item) => item.quote)).toEqual(["A quoted passage"]);

    vi.mocked(sendRoomPost).mockClear();
    const told = await sendFrom(reading("Thanks everyone"));
    expect(told.post).not.toHaveProperty("viewed");
  });

  it("posts a file with no words", async () => {
    const store = roomStore("");
    attach(store, { kind: "file", ...file });
    const { post } = await sendFrom(store);
    expect(post.attachments).toEqual([{ kind: "file", id: "f1", name: "notes.txt" }]);
  });
});

describe("a post whose block arrives while the page is fetched", () => {
  beforeEach(() => vi.mocked(sendRoomPost).mockClear());
  afterEach(() => cleanup());

  const path = "doc/product/plan/section_05.md";

  /** Presses send, lets `during` change the world while the page is being fetched, then answers. */
  async function sendWhile(store: ReturnType<typeof roomStore>, during: () => void) {
    let answer: (page: Awaited<ReturnType<typeof fetchContext>>) => void = () => {};
    vi.mocked(fetchContext).mockReturnValue(new Promise((resolve) => (answer = resolve)));
    store.set(viewedDocumentAtom, { kind: "section", path, name: "section_05" });
    const wrapper = ({ children }: { children: ReactNode }) =>
      createElement(Provider, { store }, children);
    const { result } = renderHook(() => useRoomSend(chat, target), { wrapper });
    await act(async () => result.current.send());
    act(during);
    await act(async () => answer(sourceAttachment(path, "The page", { hash: "h" })));
    expect(sendRoomPost).not.toHaveBeenCalled();
    expect(roomDraft(store.get(roomDraftsAtom), target).text).toBe("@claude read this");
  }

  it("keeps the draft when a solo planner's authoring moved", async () => {
    const store = roomStore("@claude read this");
    store.set(serverInfoAtom, { ...store.get(serverInfoAtom)!, hosted: undefined });
    const holding = { public_id: me.public_id, name: me.name, away_since: null, frees_at: null };
    store.set(authoringAtom, { holder: holding });
    await sendWhile(store, () =>
      store.set(authoringAtom, { holder: { ...holding, public_id: "other", name: "Other" } }),
    );
  });

  it("keeps the draft when the chat ended", async () => {
    const store = roomStore("@claude read this");
    const room = store.get(roomSnapshotAtom)!;
    await sendWhile(store, () =>
      store.set(roomSnapshotAtom, { ...room, chat: { ...chat, state: "ended" } }),
    );
  });
});
