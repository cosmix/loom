import type { Item, Turn } from "@/plan/api/schema-chat";
import type { MessageView, TurnView } from "@/plan/api/schema-rooms";

export const ana = { id: "ana", display_name: "Ana" };
export const ben = { id: "ben", display_name: "Ben" };

const TOKENS = { input: 0, cache_write: 0, cache_read: 0, output: 0 };

/** A message of the room, said at `at` (an RFC 3339 time) and handed to Claude when `to_claude`. */
export function said(
  id: string,
  seq: number,
  at: string,
  extra: Partial<MessageView> = {},
): MessageView {
  return {
    id,
    chat: "room-1",
    seq,
    author: ana,
    text: `words of ${id}`,
    attachments: [],
    to_claude: false,
    note: null,
    state: "posted",
    turn: null,
    at,
    ...extra,
  };
}

/** The room block the bridge pasted for a message: the item that opens its turn. */
export function opening(message: string): Item {
  return {
    type: "user",
    id: `u-${message}`,
    text: `block for ${message}`,
    attachments: [],
    delivery: "delivered",
    origin: null,
    command: null,
  };
}

export const says = (id: string, markdown: string): Item => ({ type: "text", id, markdown });

export const thinks = (id: string): Item => ({ type: "thinking", id, duration_ms: null });

/** A turn row of the room, tied to `message`, holding `items` in the order the bridge kept them. */
export function turnOf(
  id: string,
  message: string,
  startedAt: string,
  items: Item[],
  open = false,
): TurnView {
  const turn: Turn = {
    id,
    started_at: startedAt,
    duration_ms: null,
    open,
    tokens: TOKENS,
    items,
    changed_files: [],
    summaries_rebuilding: [],
  };
  return {
    id: `row-${id}`,
    asker: ana,
    message,
    outcome: open ? "running" : "finished",
    stopped_by: null,
    turn_key: `bridge/${id}`,
    turn,
  };
}
