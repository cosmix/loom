import { createStore } from "jotai";
import { expect, it } from "vitest";

import snapshotFixture from "@/plan/api/fixtures/chat-snapshot.json";
import hello from "@/plan/api/fixtures/hello.json";
import type { RoomSnapshot } from "@/plan/api/schema-rooms";
import { serverInfoAtom, youAtom } from "@/plan/state/atoms";
import { pendingPermissionsAtom, sessionAtom, turnsAtom } from "./model";
import { roomSnapshotAtom } from "./room-model";

type Person = { id: string; display_name: string; email: string };
const person = (id: string, display_name: string): Person => ({
  id,
  display_name,
  email: `${id}@example.test`,
});
const DANA = person("dana", "Dana");
const PRIYA = person("priya", "Priya");
const NOW = "2026-12-03T09:00:00Z";

const card = {
  ...snapshotFixture.turns[0].items.find((item) => item.type === "permission"),
  status: "pending",
};

function room(): RoomSnapshot {
  const chat = {
    id: "chat-1",
    feature: "demo",
    name: "Tidy section 2",
    offer: null,
    state: "needs_answer",
    people: [DANA, PRIYA],
    started_by: PRIYA,
    started_at: NOW,
    last_message_at: NOW,
  };
  const turn = { ...snapshotFixture.turns[0], id: "t1", open: true, items: [] };
  const view = { id: "t1", asker: DANA, message: "m1", outcome: "running", stopped_by: null, turn };
  const prompt = {
    chat: "chat-1",
    request_id: "req-1",
    turn: "t1",
    asker: DANA,
    card,
    answer: null,
  };
  return {
    chat,
    messages: [],
    turns: [view],
    queue: [],
    prompts: [prompt],
    returned: [],
    to_claude: false,
  } as unknown as RoomSnapshot;
}

function seenBy(viewer: Person) {
  const store = createStore();
  const server = { ...hello.server, project_key: "projection", read_only: [] };
  store.set(serverInfoAtom, {
    ...server,
    hosted: { open: false, may_create: false, needs_nickname: false, email_identifies: true },
  });
  store.set(youAtom, { public_id: viewer.id, name: viewer.display_name, person: viewer });
  store.set(roomSnapshotAtom, room());
  return store;
}

it("raises a pending room prompt only for the person it waits on", () => {
  const asker = seenBy(DANA);
  expect(asker.get(sessionAtom)?.state).toBe("permission");
  expect(asker.get(pendingPermissionsAtom)).toHaveLength(1);

  const other = seenBy(PRIYA);
  expect(other.get(sessionAtom)?.state).toBe("working");
  expect(other.get(pendingPermissionsAtom)).toEqual([]);
});

it("keeps an answered prompt's card in every member's transcript", () => {
  const store = seenBy(PRIYA);
  const answered = room();
  answered.prompts = answered.prompts.map((prompt) => ({ ...prompt, answer: "allowed" }));
  answered.chat = { ...answered.chat, state: "working" };
  store.set(roomSnapshotAtom, answered);
  const statuses = store
    .get(turnsAtom)
    .flatMap((turn) => turn.items)
    .flatMap((item) => (item.type === "permission" ? [item.status] : []));
  expect(statuses).toEqual(["allowed"]);
});
