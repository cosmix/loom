import { atom } from "jotai/vanilla";

import type {
  ChatDelta,
  ChatFrame,
  ChatSnapshot,
  SessionState,
  Turn,
} from "@/plan/api/schema-chat";
import type {
  ChatRow,
  MessageView,
  RoomFrame,
  RoomSnapshot,
  RoomState,
  ReturnedText,
} from "@/plan/api/schema-rooms";
import { connectionPhaseAtom, planSocketAtom } from "@/plan/state/atoms";
import type { Store } from "@/state/store";
import { readerIdAtom } from "./room-audience";
import { clearRecordedPosts, settleRoomPost } from "./room-posts";
import { projectRoom, upsert } from "./room-projection";
import { screenAtom } from "./screen";

type RoomEvent<Tag extends RoomFrame["room"]> = Extract<RoomFrame, { room: Tag }>;
type ReduceDelta = (snapshot: ChatSnapshot, delta: ChatDelta) => ChatSnapshot;
type PostResult = RoomEvent<"accepted"> | RoomEvent<"not_sent">;
type Room = {
  snapshot: RoomSnapshot | null;
  live: ChatSnapshot;
  typing?: RoomEvent<"typing">;
  stopped?: RoomEvent<"stopped">;
  pendingReturns?: ReturnedText[];
  ended?: RoomEvent<"ended">;
};

export const emptySnapshot = (): ChatSnapshot => ({
  session: null,
  turns: [],
  queue: [],
  previous: null,
});

const roomsAtom = atom<ReadonlyMap<string, Room>>(new Map());
/** The room the panel has open, by room id. */
export const selectRoomAtom = atom<string | null>(null);
export const roomListsAtom = atom<ReadonlyMap<string, ChatRow[]>>(new Map());
export const roomPostResultsAtom = atom<ReadonlyMap<string, PostResult>>(new Map());

function replace<K, V>(map: ReadonlyMap<K, V>, key: K, value: V): ReadonlyMap<K, V> {
  return new Map(map).set(key, value);
}

function emptyRoom(): Room {
  return { snapshot: null, live: emptySnapshot() };
}

const selectedRoomAtom = atom((get) => {
  const id = get(selectRoomAtom);
  return id === null ? undefined : get(roomsAtom).get(id);
});

export function installRoomPresence(store: Store): () => void {
  let previous = store.get(selectRoomAtom);
  const open = () => sendRoomPresence(store, "open");
  const stopSelection = store.sub(selectRoomAtom, () => {
    const closed = previous;
    previous = store.get(selectRoomAtom);
    const socket = store.get(planSocketAtom);
    if (closed !== null) socket?.send({ type: "chat", command: "close", chat: closed });
    open();
  });
  const stopSocket = store.sub(planSocketAtom, open);
  const stopConnection = store.sub(connectionPhaseAtom, () => {
    if (store.get(connectionPhaseAtom) === "open") open();
  });
  open();
  return () => {
    sendRoomPresence(store, "close");
    stopSelection();
    stopSocket();
    stopConnection();
  };
}

function sendRoomPresence(store: Store, command: "open" | "close"): void {
  const chat = store.get(selectRoomAtom);
  if (chat !== null) store.get(planSocketAtom)?.send({ type: "chat", command, chat });
}

export const roomTypingAtom = atom((get) => get(selectedRoomAtom)?.typing);
export const roomStoppedAtom = atom((get) => get(selectedRoomAtom)?.stopped);
export const roomEndedAtom = atom((get) => get(selectedRoomAtom)?.ended);

function sessionTurns(snapshot: RoomSnapshot | null, session?: string): Turn[] {
  const turns = snapshot?.turns ?? [];
  const active = session ?? turns.findLast((view) => view.turn_key)?.turn_key?.split("/")[0];
  return turns.filter(({ turn_key }) => turn_key?.split("/")[0] === active).map(({ turn }) => turn);
}

function installSnapshot(room: Room, snapshot: RoomSnapshot): Room {
  const priorReturns = room.snapshot?.returned ?? room.pendingReturns ?? [];
  return {
    ...room,
    snapshot: priorReturns.length
      ? { ...snapshot, returned: mergeReturned(priorReturns, snapshot.returned) }
      : snapshot,
    pendingReturns: undefined,
    live: { ...room.live, turns: sessionTurns(snapshot, room.live.session?.id) },
  };
}

/** The writable view is also used to seed a room in the panel's fixture store. */
export const roomSnapshotAtom = atom(
  (get) => get(selectedRoomAtom)?.snapshot ?? null,
  (get, set, snapshot: RoomSnapshot | null) => {
    if (snapshot === null) {
      set(selectRoomAtom, null);
      return;
    }
    const { id } = snapshot.chat;
    const rooms = get(roomsAtom);
    const view = installSnapshot(rooms.get(id) ?? emptyRoom(), snapshot);
    set(roomsAtom, replace(rooms, id, view));
    set(selectRoomAtom, id);
  },
);

/** The sessions that are no room, by bridge session id. */
export const sessionSnapshotsAtom = atom<ReadonlyMap<string, ChatSnapshot>>(new Map());

/** Seeds the session snapshot a write names; a write that names no session leaves none. */
export const seedSessionSnapshotAtom = atom(null, (_get, set, snapshot: ChatSnapshot) => {
  const id = snapshot.session?.id ?? snapshot.previous?.session.id;
  set(sessionSnapshotsAtom, (sessions) =>
    id === undefined ? new Map() : replace(sessions, id, snapshot),
  );
});

/** Only the selected room or the non-room session for this screen feeds the legacy chat view. */
export const screenChatSnapshotAtom = atom((get): ChatSnapshot => {
  if (get(selectRoomAtom) !== null) {
    const room = get(selectedRoomAtom);
    return room ? projectRoom(room.snapshot, room.live, get(readerIdAtom)) : emptySnapshot();
  }
  const screen = get(screenAtom);
  let latest: ChatSnapshot | undefined;
  for (const snapshot of get(sessionSnapshotsAtom).values()) {
    const session = snapshot.session ?? snapshot.previous?.session;
    if (!session) continue;
    const matches =
      session.feature !== null
        ? screen?.feature === session.feature
        : session.plan === null || screen?.plan === session.plan;
    if (screen && !matches) continue;
    const displayed = latest?.session ?? latest?.previous?.session;
    if (!displayed || session.started_at >= displayed.started_at) latest = snapshot;
  }
  return latest ?? emptySnapshot();
});

export function applySessionFrame(
  store: Store,
  frame: Extract<ChatFrame, { frame: "session" | "session_snapshot" }>,
  reduce: ReduceDelta,
): void {
  store.set(sessionSnapshotsAtom, (sessions) => {
    const next =
      frame.frame === "session_snapshot"
        ? frame.snapshot
        : reduce(sessions.get(frame.session_id) ?? emptySnapshot(), frame.delta);
    return replace(sessions, frame.session_id, next);
  });
}

function addMessage(snapshot: RoomSnapshot, message: MessageView): RoomSnapshot {
  return {
    ...snapshot,
    chat: {
      ...snapshot.chat,
      last_message_at:
        (snapshot.chat.last_message_at ?? "") > message.at
          ? snapshot.chat.last_message_at
          : message.at,
    },
    messages: upsert(snapshot.messages, message, (item) => item.id === message.id).sort(
      (a, b) => a.seq - b.seq,
    ),
  };
}

/**
 * A Claude turn that closes with something to read is the room's latest message. The delta carries
 * the turn's duration but no clock, so its end is the turn's start plus that duration.
 */
function withTurnEnd(snapshot: RoomSnapshot, turns: Turn[], delta: ChatDelta): RoomSnapshot {
  if (delta.op !== "turn_updated" || delta.open) return snapshot;
  const turn = turns.find(({ id }) => id === delta.turn_id);
  if (!turn || turn.items.every((item) => item.type === "user")) return snapshot;
  const end = new Date(Date.parse(turn.started_at) + (delta.duration_ms ?? 0));
  const last = snapshot.chat.last_message_at;
  if (Number.isNaN(end.getTime()) || (last !== null && Date.parse(last) >= end.getTime())) {
    return snapshot;
  }
  return { ...snapshot, chat: { ...snapshot.chat, last_message_at: end.toISOString() } };
}

function mergeReturned(current: ReturnedText[], added: ReturnedText[]): ReturnedText[] {
  return added.reduce(
    (texts, text) => upsert(texts, text, (item) => item.message === text.message),
    current,
  );
}

function withChatState(room: Room, state: RoomState): Room {
  const { snapshot } = room;
  return snapshot
    ? { ...room, snapshot: { ...snapshot, chat: { ...snapshot.chat, state } } }
    : room;
}

const roomStates: Record<SessionState, RoomState> = {
  starting: "starting",
  idle: "idle",
  working: "working",
  permission: "needs_answer",
  ending: "wrapping_up",
  ended: "ended",
  failed: "stopped",
};

function reduceRoomTurn(room: Room, delta: ChatDelta, reduce: ReduceDelta): Room {
  // A fresh durable snapshot can already contain the item or turn that the bridge just emitted.
  if (delta.op === "turn_added" && room.live.turns.some((turn) => turn.id === delta.turn.id)) {
    return room;
  }
  if (
    delta.op === "item_added" &&
    room.live.turns.some(
      (turn) => turn.id === delta.turn_id && turn.items.some((item) => item.id === delta.item.id),
    )
  )
    return room;

  const switching = delta.op === "session" && delta.session.id !== room.live.session?.id;
  const source = switching
    ? { ...room.live, turns: sessionTurns(room.snapshot, delta.session.id) }
    : room.live;
  const live = reduce(source, delta);
  const next = { ...room, live, stopped: delta.op === "turn_added" ? undefined : room.stopped };
  if (delta.op === "session") {
    const state = room.snapshot?.chat.state;
    const sessionState = delta.session.state;
    if (
      state === "ended" ||
      state === "wrapping_up" ||
      sessionState === "ended" ||
      sessionState === "failed"
    )
      return next;
    return withChatState(next, roomStates[sessionState]);
  }
  if (!room.snapshot || live.turns === room.live.turns) return next;
  // Raw turn ids repeat after a new session. Only views in the reducer's input may change.
  const updated = new Map(room.live.turns.map((turn, index) => [turn, live.turns[index]]));
  const snapshot = {
    ...room.snapshot,
    turns: room.snapshot.turns.map((view) => {
      const turn = updated.get(view.turn);
      return turn && turn !== view.turn ? { ...view, turn } : view;
    }),
  };
  return { ...next, snapshot: withTurnEnd(snapshot, live.turns, delta) };
}

type Increment = Exclude<RoomFrame, RoomEvent<"list" | "snapshot" | "accepted" | "not_sent">>;

function applyIncrement(room: Room, frame: Increment, reduce: ReduceDelta): Room {
  const { snapshot } = room;
  switch (frame.room) {
    case "typing":
      return { ...room, typing: frame };
    case "stopped":
      return { ...withChatState(room, "stopped"), stopped: frame };
    case "ended":
      return { ...withChatState(room, "ended"), ended: frame };
    case "turn":
      return reduceRoomTurn(room, frame.delta, reduce);
    case "returned":
      return snapshot
        ? {
            ...room,
            snapshot: { ...snapshot, returned: mergeReturned(snapshot.returned, frame.texts) },
          }
        : { ...room, pendingReturns: mergeReturned(room.pendingReturns ?? [], frame.texts) };
  }
  if (!snapshot) return room;
  return { ...room, snapshot: updateSnapshot(snapshot, frame) };
}

function updateSnapshot(
  snapshot: RoomSnapshot,
  frame: RoomEvent<"message" | "message_state" | "queue" | "people" | "prompt">,
): RoomSnapshot {
  switch (frame.room) {
    case "message": {
      const { room: _room, ...message } = frame;
      return addMessage(snapshot, message);
    }
    case "message_state":
      return {
        ...snapshot,
        messages: snapshot.messages.map((message) =>
          message.id === frame.id ? { ...message, state: frame.state } : message,
        ),
      };
    case "queue":
      return { ...snapshot, queue: frame.queue };
    case "people":
      return { ...snapshot, chat: { ...snapshot.chat, people: frame.people } };
    case "prompt": {
      const { room: _room, ...prompt } = frame;
      return {
        ...snapshot,
        prompts: upsert(snapshot.prompts, prompt, (item) => item.request_id === prompt.request_id),
      };
    }
  }
}

function updateRoomList(store: Store, feature: string, chats: ChatRow[]): void {
  store.set(roomListsAtom, (lists) => replace(lists, feature, chats));
  store.set(roomsAtom, (rooms) => {
    const next = new Map(rooms);
    for (const chat of chats) {
      const room = rooms.get(chat.id);
      if (room?.snapshot) next.set(chat.id, { ...room, snapshot: { ...room.snapshot, chat } });
    }
    return next;
  });
}

function receiveReceipt(store: Store, frame: PostResult): void {
  const post = settleRoomPost(store, frame);
  if (!post) {
    store.set(roomPostResultsAtom, (results) =>
      results.get(frame.client_id)?.room === "accepted"
        ? results
        : replace(results, frame.client_id, frame),
    );
    return;
  }
  if (frame.room !== "accepted") return;
  const room = store.get(roomsAtom).get(frame.chat);
  clearRecordedPosts(store, frame.chat, room?.snapshot?.messages ?? []);
  if (post.chat != null) return;
  const selected = store.get(selectRoomAtom);
  if (selected === null && store.get(screenAtom)?.feature === post.feature) {
    store.set(selectRoomAtom, frame.chat);
  } else if (selected !== frame.chat) {
    store.get(planSocketAtom)?.send({ type: "chat", command: "close", chat: frame.chat });
    sendRoomPresence(store, "open");
  }
}

export function applyRoomFrame(store: Store, frame: RoomFrame, reduce: ReduceDelta): void {
  switch (frame.room) {
    case "list":
      updateRoomList(store, frame.feature, frame.chats);
      return;
    case "accepted":
    case "not_sent":
      return receiveReceipt(store, frame);
    case "snapshot": {
      const { room: _room, ...snapshot } = frame;
      clearRecordedPosts(store, snapshot.chat.id, snapshot.messages);
      store.set(roomsAtom, (rooms) => {
        const { id } = snapshot.chat;
        return replace(rooms, id, installSnapshot(rooms.get(id) ?? emptyRoom(), snapshot));
      });
      return;
    }
    default:
      if (frame.room === "message") clearRecordedPosts(store, frame.chat, [frame]);
      store.set(roomsAtom, (rooms) => {
        const current = rooms.get(frame.chat) ?? emptyRoom();
        const next = applyIncrement(current, frame, reduce);
        return next === current ? rooms : replace(rooms, frame.chat, next);
      });
  }
}
