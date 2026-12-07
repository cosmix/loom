import { createStore } from "jotai/vanilla";
import { describe, expect, it } from "vitest";

import { applyChatFrame, installChatSubscription, snapshotAtom } from "@/plan/chat/model";
import { roomPostResultsAtom, roomSnapshotAtom, selectRoomAtom } from "@/plan/chat/room-model";
import { connectionAtom, planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";
import snapshot from "./fixtures/chat-snapshot.json";
import hello from "./fixtures/hello.json";
import { chatMessageSchema, permissionItemSchema } from "./schema-chat";
import { roomFrameSchema, roomSnapshotSchema } from "./schema-rooms";

const person = { id: "dana", display_name: "Dana" };
const at = "2026-12-03T09:00:00Z";
const row = {
  id: "room-1",
  feature: "demo",
  name: "Section 5",
  offer: null,
  state: "working",
  people: [person],
  started_by: person,
  started_at: at,
  last_message_at: at,
  last_message: {
    author: person,
    by_claude: false,
    excerpt: "Tidy this section",
    attachment: null,
    at,
  },
  ended_by: null,
  ended_at: null,
};
const message = {
  id: "m1",
  chat: row.id,
  seq: 1,
  author: person,
  text: "Tidy this section",
  attachments: [],
  to_claude: true,
  note: null,
  state: "delivered",
  turn: "turn-1",
  at,
};
const turn = { ...snapshot.turns[0], id: "turn-1", items: [] };
const view = {
  id: "turn-1",
  turn_key: "earlier-session/turn-1",
  asker: person,
  message: message.id,
  outcome: "running",
  stopped_by: null,
  turn,
};
const card = permissionItemSchema.parse(
  snapshot.turns[0].items.find((item) => item.type === "permission"),
);
const prompt = {
  chat: row.id,
  request_id: card.request_id,
  turn: turn.id,
  asker: person,
  card,
  answer: "allowed",
  answered_by: person,
  note: "For this check",
};
const queued = {
  id: message.id,
  author: person,
  first_line: message.text,
  waiting_for_claude: true,
};
const returned = { person: person.id, message: message.id, text: message.text };
const room = {
  chat: row,
  messages: [message],
  turns: [view],
  queue: [queued],
  prompts: [prompt],
  returned: [returned],
};
const accepted = { room: "accepted", chat: row.id, client_id: "post-1", id: message.id };
const roomFrames = [
  { room: "list", feature: row.feature, chats: [row] },
  { room: "snapshot", ...room },
  { room: "message", ...message },
  { room: "message_state", chat: row.id, id: message.id, state: "waiting_for_claude" },
  accepted,
  { room: "not_sent", chat: row.id, client_id: "post-2", reason: "This chat is ending" },
  { room: "queue", chat: row.id, queue: [queued] },
  { room: "people", chat: row.id, people: [person] },
  { room: "typing", chat: row.id, names: ["Dana"], several: false },
  { room: "turn", chat: row.id, delta: { op: "turn_added", turn } },
  { room: "prompt", ...prompt },
  { room: "stopped", chat: row.id, by: person, returned: 1 },
  { room: "ended", chat: row.id, by: null, cause: "holder" },
  { room: "returned", chat: row.id, texts: [returned] },
];

function hostedStore() {
  const store = createStore();
  const hosted = { open: false, may_create: false, needs_nickname: false, email_identifies: true };
  store.set(serverInfoAtom, { ...hello.server, hosted, read_only: [] });
  return store;
}

function applyRoom(store: ReturnType<typeof createStore>, frame: object) {
  const { type: _type, ...chat } = chatMessageSchema.parse({
    type: "chat",
    frame: "room",
    ...frame,
  });
  applyChatFrame(store, chat);
}

describe("room wire", () => {
  it.each(roomFrames)("test_parse_flattened_$room", (frame) => {
    expect(roomFrameSchema.parse(frame)).toEqual(frame);
    const message = { type: "chat", frame: "room", ...frame };
    expect(chatMessageSchema.parse(message)).toEqual(message);
  });

  it("test_reject_unknown_room_tags_and_malformed_permission_cards", () => {
    expect(roomFrameSchema.safeParse({ room: "unknown" }).success).toBe(false);
    expect(roomFrameSchema.safeParse({ room: "snapshot", snapshot: room }).success).toBe(false);
    expect(
      roomFrameSchema.safeParse({ room: "prompt", ...prompt, card: { type: "text" } }).success,
    ).toBe(false);
  });
});

describe("a chat row's last line", () => {
  const listed = (chat: object) => ({ room: "list", feature: row.feature, chats: [chat] });

  it("test_parse_a_claude_reply_a_wordless_attachment_and_an_ender", () => {
    const reply = { author: null, by_claude: true, excerpt: "Done.", attachment: null, at };
    const sent = { author: person, by_claude: false, excerpt: "", attachment: "file", at };
    for (const last_message of [reply, sent, null]) {
      const frame = listed({ ...row, last_message, ended_by: person, ended_at: at });
      expect(roomFrameSchema.parse(frame)).toEqual(frame);
    }
  });

  it("test_reject_a_last_line_with_a_missing_or_unknown_part", () => {
    const last = row.last_message;
    expect(
      roomFrameSchema.safeParse(listed({ ...row, last_message: { ...last, extra: 1 } })).success,
    ).toBe(false);
    expect(
      roomFrameSchema.safeParse(listed({ ...row, last_message: { ...last, attachment: "video" } }))
        .success,
    ).toBe(false);
    expect(
      roomFrameSchema.safeParse(listed({ ...row, last_message: { ...last, author: undefined } }))
        .success,
    ).toBe(false);
  });
});

describe("room frame delivery", () => {
  it("test_project_deltas_only_for_the_open_room", () => {
    const store = hostedStore();
    const other = { ...room, chat: { ...row, id: "room-2" }, messages: [], prompts: [] };
    applyRoom(store, { room: "snapshot", ...room });
    applyRoom(store, { room: "snapshot", ...other });
    store.set(selectRoomAtom, row.id);

    const item = { type: "text", id: "reply", markdown: "Done" };
    const delta = { op: "item_added", turn_id: turn.id, item };
    applyRoom(store, { room: "turn", chat: other.chat.id, delta });
    expect(store.get(snapshotAtom).turns[0].items).not.toContainEqual(item);

    applyRoom(store, { room: "turn", chat: row.id, delta });
    applyRoom(store, { room: "turn", chat: row.id, delta });
    expect(store.get(snapshotAtom).turns[0].items.filter(({ id }) => id === item.id)).toEqual([
      item,
    ]);
    expect(store.get(roomSnapshotAtom)?.turns[0]).toMatchObject({
      turn_key: view.turn_key,
      turn: { items: [item] },
    });

    store.set(selectRoomAtom, other.chat.id);
    expect(store.get(snapshotAtom).session?.id).toBe(other.chat.id);
    expect(store.get(snapshotAtom).turns[0].items).toEqual([item]);
  });

  it("test_receive_acknowledgement_without_a_loaded_room", () => {
    const store = hostedStore();
    const fake = fakePlanSocket();
    store.set(planSocketAtom, fake.socket);
    const stop = installChatSubscription(store);
    fake.receive(chatMessageSchema.parse({ type: "chat", frame: "room", ...accepted }));
    expect(store.get(roomPostResultsAtom).get(accepted.client_id)).toEqual(accepted);
    expect(store.get(roomSnapshotAtom)).toBeNull();
    stop();
  });

  it("test_keep_returned_text_received_before_the_room_opens", () => {
    const store = hostedStore();
    applyRoom(store, { room: "returned", chat: row.id, texts: [returned] });
    applyRoom(store, { room: "snapshot", ...room, returned: [] });
    store.set(selectRoomAtom, row.id);

    expect(store.get(roomSnapshotAtom)?.returned).toEqual([returned]);
  });

  it("test_keep_non_room_deltas_out_of_the_room_projection", () => {
    const store = hostedStore();
    store.set(roomSnapshotAtom, roomSnapshotSchema.parse(room));
    const session_id = snapshot.session.id;
    applyChatFrame(
      store,
      chatMessageSchema.parse({
        type: "chat",
        frame: "session_snapshot",
        session_id,
        snapshot,
      }),
    );
    applyChatFrame(
      store,
      chatMessageSchema.parse({
        type: "chat",
        frame: "session",
        session_id,
        delta: { op: "queue", queue: [] },
      }),
    );

    expect(store.get(snapshotAtom).session?.id).toBe(row.id);
    expect(store.get(snapshotAtom).queue).toHaveLength(1);
    store.set(selectRoomAtom, null);
    expect(store.get(snapshotAtom).session?.id).toBe(session_id);
    expect(store.get(snapshotAtom).queue).toEqual([]);
  });

  it("test_send_presence_on_switch_reconnect_and_unmount", () => {
    const store = hostedStore();
    const fake = fakePlanSocket();
    store.set(planSocketAtom, fake.socket);
    store.set(roomSnapshotAtom, roomSnapshotSchema.parse(room));
    const stop = installChatSubscription(store);
    store.set(selectRoomAtom, "room-2");
    store.set(connectionAtom, { phase: "open", everOpen: true, lastMessageAt: 0 });
    stop();

    expect(fake.sent).toEqual([
      { type: "chat", command: "open", chat: row.id },
      { type: "chat", command: "close", chat: row.id },
      { type: "chat", command: "open", chat: "room-2" },
      { type: "chat", command: "open", chat: "room-2" },
      { type: "chat", command: "close", chat: "room-2" },
    ]);
  });
});
