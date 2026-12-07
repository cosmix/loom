import { createStore } from "jotai";
import { expect, it } from "vitest";

import hello from "@/plan/api/fixtures/hello.json";
import type { ChatDelta } from "@/plan/api/schema-chat";
import { serverInfoAtom } from "@/plan/state/atoms";
import { applyChatFrame } from "./model";
import { roomSnapshotAtom } from "./room-model";
import { ROOM_AT, roomOf, roomTurn } from "./room-test-kit";

const TOKENS = { input: 0, cache_write: 0, cache_read: 0, output: 0 };

function seat(snapshot = roomOf()) {
  const store = createStore();
  store.set(serverInfoAtom, {
    ...hello.server,
    project_key: "room-model",
    read_only: [],
    hosted: { open: false, may_create: false, needs_nickname: false, email_identifies: true },
  });
  store.set(roomSnapshotAtom, snapshot);
  return store;
}

function closed(durationMs: number | null, open = false): ChatDelta {
  return {
    op: "turn_updated",
    turn_id: "t1",
    duration_ms: durationMs,
    open,
    tokens: TOKENS,
    changed_files: [],
    summaries_rebuilding: [],
  };
}

it("advances last_message_at when a Claude turn ends with items", () => {
  const store = seat();
  applyChatFrame(store, roomTurn("room-1", closed(5000)));
  expect(store.get(roomSnapshotAtom)?.chat.last_message_at).toBe("2026-12-03T09:00:05.000Z");
});

it("keeps last_message_at when the turn is still open or has nothing to read", () => {
  const open = seat();
  applyChatFrame(open, roomTurn("room-1", closed(5000, true)));
  expect(open.get(roomSnapshotAtom)?.chat.last_message_at).toBe(ROOM_AT);

  const empty = roomOf();
  empty.turns = empty.turns.map((view) => ({ ...view, turn: { ...view.turn, items: [] } }));
  const store = seat(empty);
  applyChatFrame(store, roomTurn("room-1", closed(5000)));
  expect(store.get(roomSnapshotAtom)?.chat.last_message_at).toBe(ROOM_AT);
});

it("never moves last_message_at back behind a later person message", () => {
  const later = roomOf();
  later.chat = { ...later.chat, last_message_at: "2026-12-03T09:10:00Z" };
  const store = seat(later);
  applyChatFrame(store, roomTurn("room-1", closed(5000)));
  expect(store.get(roomSnapshotAtom)?.chat.last_message_at).toBe("2026-12-03T09:10:00Z");
});
