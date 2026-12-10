// A solo planner's chat panel for tests: the store of a browser, the panel in a router, and the
// room frames the server sends it.
import { act, fireEvent, render, screen } from "@testing-library/react";
import { Provider } from "jotai";
import { MemoryRouter } from "react-router";

import fixture from "@/plan/api/fixtures/chat-snapshot.json";
import hello from "@/plan/api/fixtures/hello.json";
import { checklistViewSchema } from "@/plan/api/schema";
import type { ChatFrame } from "@/plan/api/schema-chat";
import type { ChatRow, RoomSnapshot } from "@/plan/api/schema-rooms";
import {
  authoringAtom,
  planSocketAtom,
  projectAtom,
  serverInfoAtom,
  youAtom,
} from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";
import { applyChatFrame } from "./model";
import { ChatPanel, ChatRegistrations } from "./panel";
import { ChatSheetButton } from "./panel-collapse";
import { storeFor } from "./panel-test-kit";
import { roomOf } from "./room-test-kit";

export type Store = ReturnType<typeof storeFor>;

export const FEATURE = "alpha";
const AT = "2026-12-03T09:00:00Z";
// On a solo planner every chat, message and prompt is the planner's own: its id is "local".
export const LOCAL = { id: "local", display_name: "Ada" };
export const DANA = { public_id: "dana-browser", name: "Dana" };

export function chatRow(id: string, name: string, state: ChatRow["state"]): ChatRow {
  const ended = state === "ended";
  return {
    id,
    feature: FEATURE,
    name,
    offer: null,
    state,
    people: [LOCAL],
    started_by: LOCAL,
    started_at: AT,
    last_message_at: AT,
    last_message: null,
    ended_by: ended ? LOCAL : null,
    ended_at: ended ? AT : null,
  };
}

export function soloRoom(row: ChatRow, extra: Partial<RoomSnapshot> = {}): RoomSnapshot {
  const base = roomOf(row.id, FEATURE);
  const turns = base.turns.map((turn) => ({ ...turn, asker: LOCAL }));
  return { ...base, chat: row, turns, ...extra };
}

export function message(id: string, seq: number, text: string, chat: string) {
  const base = { id, chat, seq, author: LOCAL, text, attachments: [], to_claude: true };
  return { ...base, note: null, state: "delivered" as const, turn: null, at: AT };
}

export function promptOf(chat: string, requestId = "req-1"): RoomSnapshot["prompts"][number] {
  const card = fixture.turns[0].items.find((item) => item.type === "permission");
  const base = { chat, request_id: requestId, turn: "t1", asker: LOCAL };
  return {
    ...base,
    card: { ...card, request_id: requestId },
    answer: null,
    answered_by: null,
    note: null,
  } as never;
}

/** A solo store: no hosted view, a reader with no person, `holder` holding authoring. */
export function soloStore(holder = { public_id: hello.you.public_id, name: hello.you.name }) {
  const store = storeFor();
  store.set(serverInfoAtom, { ...store.get(serverInfoAtom)!, hosted: undefined, read_only: [] });
  store.set(youAtom, { ...hello.you, person: null });
  store.set(authoringAtom, { holder: { ...holder, away_since: null, frees_at: null } });
  const checklists = hello.checklists.map((item) => checklistViewSchema.parse(item));
  const features = checklists.map((checklist) => ({ ...checklist, feature: FEATURE }));
  store.set(projectAtom, { checklists: features, standalone: [], moves: [] });
  return store;
}

/** The Chat button and the panel on the feature's route. */
export function seat(store: Store) {
  const fake = fakePlanSocket();
  store.set(planSocketAtom, fake.socket);
  render(
    <Provider store={store}>
      <MemoryRouter initialEntries={[`/f/${FEATURE}`]}>
        <ChatRegistrations />
        <ChatSheetButton />
        <ChatPanel />
      </MemoryRouter>
    </Provider>,
  );
  return fake;
}

export const play = (store: Store, frame: unknown) =>
  act(() => applyChatFrame(store, frame as ChatFrame));
export const listOf = (store: Store, chats: ChatRow[]) =>
  play(store, { frame: "room", room: "list", feature: FEATURE, chats });

/** Opens `room` from the list and applies its snapshot. */
export async function openChat(store: Store, room: RoomSnapshot) {
  fireEvent.click(await screen.findByRole("button", { name: new RegExp(`^${room.chat.name}`) }));
  play(store, { frame: "room", room: "snapshot", ...room });
}

/** The `chat` commands of one kind the panel tried to send. */
export const commandsOf = (fake: ReturnType<typeof fakePlanSocket>, command: string) =>
  fake.send.mock.calls
    .map(([sent]) => sent as unknown as Record<string, unknown>)
    .filter((sent) => sent.type === "chat" && sent.command === command);
