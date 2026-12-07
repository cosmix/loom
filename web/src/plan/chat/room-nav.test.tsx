import { act, cleanup, render, screen } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { afterEach, expect, it } from "vitest";

import hello from "@/plan/api/fixtures/hello.json";
import type { ChatRow } from "@/plan/api/schema-rooms";
import { serverInfoAtom } from "@/plan/state/atoms";
import { RoomHead } from "./room-head";
import { selectRoomAtom } from "./room-model";
import { useRoomNav } from "./room-nav";

afterEach(cleanup);

const person = { id: "dana", display_name: "Dana" };
const row = (id: string): ChatRow => ({
  id,
  feature: "demo",
  name: `Chat ${id}`,
  offer: null,
  state: "idle",
  people: [person],
  started_by: person,
  started_at: "2026-12-05T09:00:00+00:00",
  last_message_at: null,
  last_message: null,
  ended_by: null,
  ended_at: null,
});

function Nav({ open }: { open: string }) {
  const nav = useRoomNav();
  return (
    <button type="button" onClick={() => nav.open(open)}>
      Open
    </button>
  );
}

function seat(heads: string[]) {
  const store = createStore();
  store.set(serverInfoAtom, {
    ...hello.server,
    project_key: "room-nav",
    read_only: [],
    hosted: { open: false, may_create: false, needs_nickname: false, email_identifies: true },
  });
  const draw = (shown: string[]) => (
    <Provider store={store}>
      <Nav open="a" />
      {shown.map((id) => (
        <RoomHead key={id} chat={row(id)} />
      ))}
    </Provider>
  );
  const view = render(draw(heads));
  return { store, show: (shown: string[]) => view.rerender(draw(shown)) };
}

const title = (id: string) => screen.getByRole("heading", { name: `Chat ${id}` });

it("test_a_chat_the_reader_opens_takes_the_focus_on_its_title", () => {
  const { store, show } = seat([]);
  act(() => screen.getByRole("button", { name: "Open" }).click());
  expect(store.get(selectRoomAtom)).toBe("a");
  show(["a"]);
  expect(document.activeElement).toBe(title("a"));
});

it("test_a_request_for_a_chat_that_never_drew_a_head_does_not_pull_the_focus_into_another", () => {
  const { store, show } = seat([]);
  act(() => screen.getByRole("button", { name: "Open" }).click());
  // The chat opened by the reader never draws a head; a mention opens another one later.
  act(() => store.set(selectRoomAtom, "b"));
  show(["b"]);
  expect(document.activeElement).not.toBe(title("b"));
});
