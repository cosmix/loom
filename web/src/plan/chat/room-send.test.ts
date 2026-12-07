import { act, cleanup, renderHook } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { createElement, type ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { ChatRow } from "@/plan/api/schema-rooms";
import { connectionAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";
import { draftAtom } from "./drafts";
import { roomDraftsAtom, type RoomTarget } from "./room-drafts";
import { sendRoomPost } from "./room-posts";
import { useRoomSend } from "./room-send";

vi.mock("./room-posts", async (importOriginal) => ({
  ...(await importOriginal<typeof import("./room-posts")>()),
  sendRoomPost: vi.fn(),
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

/** A hosted store with `text` typed into the room draft. */
function roomStore(text: string) {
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
  return store;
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

  it.each([
    ["Shall we start on section 2?", false],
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
    store.set(draftAtom, { text: "", attachments: [{ kind: "file", ...file }, passage] });
    const { post, shown } = await sendFrom(store);
    expect(post.attachments).toEqual([
      expect.objectContaining({ kind: "source", quote: "A quoted passage" }),
      { kind: "file", id: "f1", name: "notes.txt" },
    ]);
    expect(post.threads).toEqual([{ attachment: 0, thread: "thread-1" }]);
    // What the transcript draws until the room's record arrives: the file keeps its name and size.
    expect(shown.map((item) => item.kind)).toEqual(["source", "file"]);
    expect(shown[1].file).toEqual(file);
    expect(store.get(draftAtom).attachments).toEqual([]);
  });

  it("posts a file with no words", async () => {
    const store = roomStore("");
    store.set(draftAtom, { text: "", attachments: [{ kind: "file", ...file }] });
    const { post } = await sendFrom(store);
    expect(post.attachments).toEqual([{ kind: "file", id: "f1", name: "notes.txt" }]);
  });
});
