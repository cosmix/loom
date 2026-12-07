import { cleanup, render, screen, within } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { afterEach, expect, it } from "vitest";

import hello from "@/plan/api/fixtures/hello.json";
import type { ChatRow, MessageView, RoomSnapshot, TurnView } from "@/plan/api/schema-rooms";
import { serverInfoAtom } from "@/plan/state/atoms";
import { applyChatFrame } from "./model";
import { roomSnapshotAtom } from "./room-model";
import { ana, ben, opening, said, says, thinks, turnOf } from "./room-order-kit";
import { roomTurn } from "./room-test-kit";
import { RoomTranscript } from "./room-transcript";
import css from "./room-transcript.css?raw";

afterEach(cleanup);

const chat: ChatRow = {
  id: "room-1",
  feature: "demo",
  name: "Section 01",
  offer: null,
  state: "working",
  people: [ana, ben],
  started_by: ana,
  started_at: "2026-12-07T14:50:00Z",
  last_message_at: "2026-12-07T14:55:44Z",
  last_message: null,
  ended_by: null,
  ended_at: null,
};

function roomOf(messages: MessageView[], turns: TurnView[], queue: RoomSnapshot["queue"] = []) {
  return { chat, messages, turns, queue, prompts: [], returned: [] } satisfies RoomSnapshot;
}

function seat(snapshot: RoomSnapshot) {
  const store = createStore();
  store.set(serverInfoAtom, {
    ...hello.server,
    project_key: "room-order",
    read_only: [],
    hosted: { open: false, may_create: false, needs_nickname: false, email_identifies: true },
  });
  store.set(roomSnapshotAtom, snapshot);
  return store;
}

function draw(store: ReturnType<typeof seat>) {
  const room = store.get(roomSnapshotAtom)!;
  return render(
    <Provider store={store}>
      <MemoryRouter>
        <RoomTranscript room={room} />
      </MemoryRouter>
    </Provider>,
  );
}

const asked = [
  said("m6", 6, "2026-12-07T14:55:02Z", { to_claude: true, state: "delivered", turn: "row-t2" }),
  said("m7", 7, "2026-12-07T14:55:44Z", {
    to_claude: true,
    state: "delivered",
    author: ben,
    turn: "row-t3",
  }),
];

/** Two questions sent a minute apart, each turn holding its own answer. */
const bridgeTurns = () => [
  {
    ...turnOf("t2", "m6", "2026-12-07T14:55:02Z", [
      opening("m6"),
      thinks("a1"),
      says("a2", "ANSWER-ONE"),
    ]),
    asker: ana,
  },
  {
    ...turnOf("t3", "m7", "2026-12-07T14:55:45Z", [opening("m7"), says("b2", "ANSWER-TWO")]),
    asker: ben,
  },
];

function exchanges(container: HTMLElement) {
  return [...container.querySelectorAll<HTMLElement>(".chat-transcript-flow > .chat-turn")];
}

it("draws each answer under the question it answers", () => {
  const { container } = draw(seat(roomOf(asked, bridgeTurns())));
  const [first, second] = exchanges(container);
  expect(within(first).getByText("words of m6")).toBeTruthy();
  expect(within(first).getByText("replying to Ana")).toBeTruthy();
  expect(within(first).getByText("ANSWER-ONE")).toBeTruthy();
  expect(within(first).queryByText("ANSWER-TWO")).toBeNull();
  expect(within(second).getByText("words of m7")).toBeTruthy();
  expect(within(second).getByText("replying to Ben")).toBeTruthy();
  expect(within(second).getByText("ANSWER-TWO")).toBeTruthy();
  expect(within(second).queryByText("ANSWER-ONE")).toBeNull();
});

it("heads no Claude turn for an addressed message that waits in the queue", () => {
  const waiting = said("m7", 7, "2026-12-07T14:55:44Z", {
    to_claude: true,
    author: ben,
    state: "queued",
  });
  const running = turnOf("t2", "m6", "2026-12-07T14:55:02Z", [opening("m6"), thinks("a1")], true);
  const queue = [{ id: "m7", author: ben, first_line: "words of m7", waiting_for_claude: false }];
  const { container } = draw(seat(roomOf([asked[0], waiting], [running], queue)));
  expect(screen.getAllByRole("region", { name: "Claude turn" })).toHaveLength(1);
  expect(screen.queryByText("replying to Ben")).toBeNull();
  expect(exchanges(container)).toHaveLength(1);
});

it("draws the same after the bridge's items arrive live as after a reload", () => {
  const settled = bridgeTurns();
  const early = settled.map((view, index) =>
    index === 1 ? { ...view, turn: { ...view.turn, items: view.turn.items.slice(0, 1) } } : view,
  );
  const live = seat(roomOf(asked, early));
  for (const item of settled[1].turn.items.slice(1)) {
    applyChatFrame(live, roomTurn("room-1", { op: "item_added", turn_id: "t3", item }));
  }
  const reloaded = seat(roomOf(asked, settled));
  const text = (store: ReturnType<typeof seat>) => {
    const view = draw(store);
    const result = view.container.textContent;
    view.unmount();
    return result;
  };
  expect(text(live)).toBe(text(reloaded));
});

it("keeps a wide table of a reply inside its own scrolling box that wraps a narrow panel", () => {
  const table = "| a | b |\n| - | - |\n| one | two |";
  const turn = turnOf("t2", "m6", "2026-12-07T14:55:02Z", [opening("m6"), says("a", table)]);
  const { container } = draw(seat(roomOf([asked[0]], [turn])));
  const box = container.querySelector<HTMLElement>(".chat-room-turn .md-table-scroll");
  expect(box?.getAttribute("role")).toBe("region");
  expect(box?.tabIndex).toBe(0);
  expect(box?.querySelector("table")).toBeTruthy();
  // jsdom lays nothing out: the stylesheet's rules for the reply's tables are read as written.
  expect(css).toMatch(/\.chat-room-turn \.md-table th\s*\{\s*white-space: normal;/);
});
