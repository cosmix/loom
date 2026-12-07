import { expect, it } from "vitest";

import { arrange, type Entry } from "./room-order";
import { ben, opening, said, says, thinks, turnOf } from "./room-order-kit";

const ids = (entries: Entry[]) =>
  entries.map((entry) =>
    entry.kind === "message" ? entry.message.id : `turn:${entry.turn.turn.id}`,
  );

const itemIds = (turn: { turn: { items: { id: string }[] } } | undefined) =>
  turn?.turn.items.map(({ id }) => id);

// Two questions a minute apart: each turn holds its own question's block and answer.
const asked = [
  said("m6", 6, "2026-12-07T14:55:02Z", { to_claude: true, state: "delivered" }),
  said("m7", 7, "2026-12-07T14:55:44Z", { to_claude: true, state: "delivered", author: ben }),
];
const answered = () => [
  turnOf("t2", "m6", "2026-12-07T14:55:02Z", [opening("m6"), thinks("a1"), says("a2", "one")]),
  turnOf("t3", "m7", "2026-12-07T14:55:45Z", [opening("m7"), thinks("b1"), says("b2", "two")]),
];

it("draws each answer under the message it answers, in the order they were said", () => {
  const views = answered();
  const entries = arrange(asked, views);
  expect(ids(entries)).toEqual(["m6", "m7"]);
  const [first, second] = entries.map((entry) => (entry.kind === "message" ? entry.turn : null));
  expect(first).toBe(views[0]);
  expect(second).toBe(views[1]);
  expect(itemIds(first ?? undefined)).toEqual(["u-m6", "a1", "a2"]);
  expect(itemIds(second ?? undefined)).toEqual(["u-m7", "b1", "b2"]);
});

it("keeps a people-only message after the answer that began before it", () => {
  const messages = [
    said("m1", 1, "2026-12-07T10:00:00Z", { to_claude: true, state: "delivered" }),
    said("m2", 2, "2026-12-07T10:00:09Z"),
  ];
  const views = [turnOf("t1", "m1", "2026-12-07T10:00:01Z", [opening("m1"), says("a", "x")])];
  const entries = arrange(messages, views);
  expect(ids(entries)).toEqual(["m1", "m2"]);
  expect(entries[0].kind === "message" && entries[0].turn?.turn.id).toBe("t1");
  expect(entries[1].kind === "message" && entries[1].turn).toBeUndefined();
});

it("places a turn tied to no message among the messages by its start", () => {
  const messages = [
    said("m1", 1, "2026-12-07T10:00:00Z"),
    said("m2", 2, "2026-12-07T10:10:00Z"),
    said("m3", 3, ""),
  ];
  const early = turnOf("t1", "", "2026-12-07T10:05:00Z", [says("a", "x")]);
  const late = turnOf("t2", "", "2026-12-07T10:20:00Z", [says("b", "y")]);
  expect(ids(arrange(messages, [early, late]))).toEqual(["m1", "turn:t1", "m2", "m3", "turn:t2"]);
});
