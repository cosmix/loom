import { act, cleanup, renderHook } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { createElement, type ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { ChatRow } from "@/plan/api/schema-rooms";
import { connectionAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";
import { toAttachmentInput } from "./commands";
import { draftAtom } from "./drafts";
import { roomDraftsAtom, type RoomTarget } from "./room-drafts";
import { roomSnapshotAtom } from "./room-model";
import { sendRoomPost } from "./room-posts";
import { useRoomSend } from "./room-send";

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

/** The chip a group's Discuss in chat leaves in the draft, and the input it must send as. */
const chip = {
  kind: "findings" as const,
  feature: "plan",
  ids: ["F-1", "F-2"],
  group: "G-1",
  label: "G-1 · 2 findings",
};
const input = { ...chip };

/** A hosted store: an open room with one message from someone else and `text` typed. */
function hostedStore(text: string) {
  const store = createStore();
  store.set(serverInfoAtom, {
    project: "p",
    project_key: "findings-send",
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
    messages: [],
    turns: [],
    queue: [],
    prompts: [],
    returned: [],
  });
  return store;
}

/** Presses send and returns what the one room post carried. */
async function sendOnce(store: ReturnType<typeof hostedStore>) {
  const wrapper = ({ children }: { children: ReactNode }) =>
    createElement(Provider, { store }, children);
  const { result } = renderHook(() => useRoomSend(chat, target), { wrapper });
  await act(async () => {
    result.current.send();
  });
  expect(sendRoomPost).toHaveBeenCalledTimes(1);
  const [, post] = vi.mocked(sendRoomPost).mock.calls[0];
  return post;
}

describe("a findings chip on send", () => {
  beforeEach(() => vi.mocked(sendRoomPost).mockClear());
  afterEach(() => cleanup());

  it("goes out as a findings input in solo chat and in the room post", async () => {
    expect(toAttachmentInput(chip)).toEqual(input);

    const store = hostedStore("@claude what do these have in common");
    store.set(draftAtom, { text: "", attachments: [chip] });
    const post = await sendOnce(store);
    expect(post.attachments).toEqual([input]);
    expect(post.attachments.map((sent) => sent.kind)).not.toContain("summary");
    expect(post.attachments.map((sent) => sent.kind)).not.toContain("source");
  });
});
