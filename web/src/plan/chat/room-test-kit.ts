import snapshotFixture from "@/plan/api/fixtures/chat-snapshot.json";
import { sessionViewSchema, type ChatDelta, type ChatFrame } from "@/plan/api/schema-chat";
import type { RoomSnapshot } from "@/plan/api/schema-rooms";

export const ROOM_AT = "2026-12-03T09:00:00Z";

const dana = { id: "dana", display_name: "Dana", email: "dana@example.test" };

/** A hosted room whose one open turn already holds Claude's reply, for tests that move its state. */
export function roomOf(chat = "room-1", feature = "alpha"): RoomSnapshot {
  const items = snapshotFixture.turns[0].items.filter(({ type }) => type === "text");
  const turn = { ...snapshotFixture.turns[0], id: "t1", started_at: ROOM_AT, open: true, items };
  const view = { id: "t1", asker: dana, message: "m1", outcome: "running", stopped_by: null, turn };
  return {
    chat: {
      id: chat,
      feature,
      name: "Tidy section 2",
      offer: null,
      state: "working",
      people: [dana],
      started_by: dana,
      started_at: ROOM_AT,
      last_message_at: ROOM_AT,
    },
    messages: [],
    turns: [view],
    queue: [],
    prompts: [],
    returned: [],
  } as unknown as RoomSnapshot;
}

/** The bridge session a room starts on its first message: its id is not the room's. */
export function bridgeSession(id = "bridge-1", feature = "alpha") {
  return sessionViewSchema.parse({ ...snapshotFixture.session, id, feature, state: "idle" });
}

/** A room's turn frame, as the server relays a bridge delta to the room's members. */
export function roomTurn(chat: string, delta: ChatDelta): ChatFrame {
  return { frame: "room", room: "turn", chat, delta };
}
