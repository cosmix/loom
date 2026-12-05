import { act, cleanup, renderHook } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { createElement, type ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { ChatRow } from "@/plan/api/schema-rooms";
import { connectionAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";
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
};

/** Types `text` into the room draft, presses send and returns whether the post addresses Claude. */
async function addressesClaude(text: string): Promise<boolean> {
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
  store.set(roomDraftsAtom, target, () => ({ text, toClaude: false, mentions: [] }));
  const wrapper = ({ children }: { children: ReactNode }) =>
    createElement(Provider, { store }, children);
  const { result } = renderHook(() => useRoomSend(chat, target), { wrapper });
  await act(async () => {
    result.current.send();
  });
  expect(sendRoomPost).toHaveBeenCalledTimes(1);
  return vi.mocked(sendRoomPost).mock.calls[0][3];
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
});
