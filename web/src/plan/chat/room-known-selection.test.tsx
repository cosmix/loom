import { act, render } from "@testing-library/react";
import { Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { beforeAll, expect, it } from "vitest";

import type { ChatRow, RoomSnapshot } from "@/plan/api/schema-rooms";
import { featureRolesAtom } from "@/plan/members/role-atoms";
import { planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";
import { ChatPanel, ChatRegistrations } from "./panel";
import { installPanelLifecycle, storeFor } from "./panel-test-kit";
import { roomListsAtom, roomSnapshotAtom, selectRoomAtom } from "./room-model";

beforeAll(async () => {
  await import("./room-content");
});

installPanelLifecycle();

const dana = { id: "dana", display_name: "Dana" };
const at = "2026-12-03T09:00:00Z";
const row: ChatRow = {
  id: "room",
  feature: "demo",
  name: "Section 05",
  offer: null,
  state: "idle",
  people: [dana],
  started_by: dana,
  started_at: at,
  last_message_at: at,
  last_message: null,
  ended_by: null,
  ended_at: null,
};
const snapshot = (chat: ChatRow): RoomSnapshot => ({
  chat,
  messages: [],
  turns: [],
  queue: [],
  prompts: [],
  returned: [],
});
const LIST = { type: "chat", command: "list", feature: "demo" };

function seat(rows: ChatRow[] | null) {
  const store = storeFor();
  store.set(serverInfoAtom, {
    ...store.get(serverInfoAtom)!,
    hosted: { open: false, may_create: false, needs_nickname: false, email_identifies: true },
  });
  store.set(featureRolesAtom, new Map([["demo", "editor"]]));
  if (rows) store.set(roomListsAtom, new Map([["demo", rows]]));
  const fake = fakePlanSocket();
  store.set(planSocketAtom, fake.socket);
  render(
    <Provider store={store}>
      <MemoryRouter initialEntries={["/f/demo"]}>
        <ChatRegistrations />
        <ChatPanel />
      </MemoryRouter>
    </Provider>,
  );
  const lists = () =>
    fake.sent.filter((message) => "command" in message && message.command === "list");
  const answer = (chats: ChatRow[]) =>
    fake.receive({ type: "chat", frame: "room", room: "list", feature: "demo", chats });
  return { store, fake, lists, answer };
}

it("clears a selection that names a kickoff or a solo session once the list says it is no chat", () => {
  const { store, lists, answer } = seat([row]);
  const asked = lists().length;
  // Following or Go to hands over the id of a session that is no room of this feature.
  act(() => store.set(selectRoomAtom, "kickoff-session"));
  expect(store.get(selectRoomAtom)).toBe("kickoff-session");
  // The list in hand may be older than the selection, so it is asked for again first.
  expect(lists()).toHaveLength(asked + 1);
  expect(lists().at(-1)).toEqual(LIST);
  answer([row]);
  expect(store.get(selectRoomAtom)).toBeNull();
});

it("keeps a selection the fresh list holds: a chat started a moment ago", () => {
  const { store, answer } = seat([row]);
  const started = { ...row, id: "started", name: "Just started" };
  act(() => store.set(selectRoomAtom, started.id));
  answer([row, started]);
  expect(store.get(selectRoomAtom)).toBe(started.id);
});

it("keeps a selection whose chat has opened, whatever the list holds", () => {
  const { store, answer, lists } = seat([]);
  const asked = lists().length;
  act(() => store.set(roomSnapshotAtom, snapshot(row)));
  answer([]);
  expect(store.get(selectRoomAtom)).toBe(row.id);
  expect(lists()).toHaveLength(asked);
});

it("waits for the feature's list before judging a selection", () => {
  const { store, answer } = seat(null);
  act(() => store.set(selectRoomAtom, "kickoff-session"));
  expect(store.get(selectRoomAtom)).toBe("kickoff-session");
  // The first list arrives: the selection is not in it, so it is asked about once more.
  answer([row]);
  expect(store.get(selectRoomAtom)).toBe("kickoff-session");
  answer([row]);
  expect(store.get(selectRoomAtom)).toBeNull();
});
