import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import hostedFixture from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import type { LiveLocation } from "@/plan/api/schema-live-presence";
import { roomListsAtom, selectRoomAtom } from "@/plan/chat/room-model";
import { roomOf } from "@/plan/chat/room-test-kit";
import { screenAtom } from "@/plan/chat/screen";
import { chatSheetOpenAtom } from "@/plan/chat/sheet-state";
import { serverInfoAtom } from "@/plan/state/atoms";

import { openRoom, useGoTo } from "./person-actions";

const place: LiveLocation = { kind: "chat", id: "room-1", name: "Tidy section 2" };

function GoTo({ feature }: { feature: string }) {
  const goTo = useGoTo(feature, place);
  return <button onClick={goTo}>Go</button>;
}

function listed(store: ReturnType<typeof createStore>, ...ids: string[]) {
  act(() =>
    store.set(roomListsAtom, new Map([["alpha", ids.map((id) => roomOf(id, "alpha").chat)]])),
  );
}

function seat(path: string, screen: string | null, rooms: string[] | null = ["room-1"]) {
  const store = createStore();
  if (rooms)
    store.set(roomListsAtom, new Map([["alpha", rooms.map((id) => roomOf(id, "alpha").chat)]]));
  store.set(serverInfoAtom, serverInfoSchema.parse(hostedFixture));
  store.set(screenAtom, screen === null ? null : { feature: screen, plan: null });
  render(
    <Provider store={store}>
      <MemoryRouter initialEntries={[path]}>
        <GoTo feature="alpha" />
      </MemoryRouter>
    </Provider>,
  );
  return store;
}

beforeEach(() => vi.useFakeTimers());

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

it("test_go_to_a_person_in_a_chat_selects_the_room_and_shows_the_panel", () => {
  const store = seat("/f/alpha/product", "alpha");
  fireEvent.click(screen.getByRole("button", { name: "Go" }));
  expect(store.get(selectRoomAtom)).toBe("room-1");
  expect(store.get(chatSheetOpenAtom)).toBe(true);
});

it("test_go_to_a_chat_from_another_screen_selects_the_room_once_the_feature_shows", () => {
  const store = seat("/f/beta/product", "beta");
  fireEvent.click(screen.getByRole("button", { name: "Go" }));
  // The screen closes the previous feature's room as the route lands, so nothing is chosen yet.
  expect(store.get(selectRoomAtom)).toBeNull();
  act(() => {
    store.set(selectRoomAtom, null);
    store.set(screenAtom, { feature: "alpha", plan: null });
  });
  expect(store.get(selectRoomAtom)).toBe("room-1");
});

it("test_go_to_a_chat_the_feature_does_not_list_selects_nothing", () => {
  const store = seat("/f/alpha/product", "alpha", ["other-room"]);
  fireEvent.click(screen.getByRole("button", { name: "Go" }));
  expect(store.get(selectRoomAtom)).toBeNull();
  expect(store.get(chatSheetOpenAtom)).toBe(true);
});

it("test_go_to_a_chat_waits_for_the_feature_list_to_load", () => {
  const store = seat("/f/alpha/product", "alpha", null);
  fireEvent.click(screen.getByRole("button", { name: "Go" }));
  expect(store.get(selectRoomAtom)).toBeNull();
  listed(store, "room-1");
  expect(store.get(selectRoomAtom)).toBe("room-1");
});

it("test_go_to_a_chat_stops_watching_when_the_navigation_never_lands", () => {
  const store = seat("/f/beta/product", "beta");
  fireEvent.click(screen.getByRole("button", { name: "Go" }));
  act(() => vi.advanceTimersByTime(60_000));
  // A screen change long after the wait would have taken the room, were it still watching.
  act(() => store.set(screenAtom, { feature: "alpha", plan: null }));
  expect(store.get(selectRoomAtom)).toBeNull();
});

it("test_go_to_a_chat_stops_watching_when_the_reader_lands_elsewhere", () => {
  const store = seat("/f/beta/product", "beta");
  fireEvent.click(screen.getByRole("button", { name: "Go" }));
  act(() => store.set(screenAtom, { feature: "gamma", plan: null }));
  act(() => store.set(screenAtom, { feature: "alpha", plan: null }));
  expect(store.get(selectRoomAtom)).toBeNull();
});

it("test_go_to_a_chat_started_moments_ago_waits_for_the_list_to_hold_it", () => {
  const store = seat("/f/alpha/product", "alpha", ["other-room"]);
  fireEvent.click(screen.getByRole("button", { name: "Go" }));
  expect(store.get(selectRoomAtom)).toBeNull();
  listed(store, "other-room", "room-1");
  expect(store.get(selectRoomAtom)).toBe("room-1");
});

it("test_a_second_go_to_ends_the_first_pending_watch", () => {
  const store = seat("/f/alpha/product", "alpha", ["room-2"]);
  act(() => openRoom(store, "alpha", "room-1"));
  act(() => openRoom(store, "alpha", "room-2"));
  expect(store.get(selectRoomAtom)).toBe("room-2");
  listed(store, "room-1", "room-2");
  expect(store.get(selectRoomAtom)).toBe("room-2");
});

it("test_a_second_go_to_ends_the_first_pending_watch_even_when_it_waits_too", () => {
  const store = seat("/f/alpha/product", "alpha", ["other-room"]);
  act(() => openRoom(store, "alpha", "room-1"));
  act(() => openRoom(store, "alpha", "room-2"));
  listed(store, "other-room", "room-1");
  expect(store.get(selectRoomAtom)).toBeNull();
  listed(store, "other-room", "room-1", "room-2");
  expect(store.get(selectRoomAtom)).toBe("room-2");
});

it("test_choosing_another_chat_by_hand_ends_the_pending_watch", () => {
  const store = seat("/f/alpha/product", "alpha", ["room-2"]);
  act(() => openRoom(store, "alpha", "room-1"));
  act(() => store.set(selectRoomAtom, "room-2"));
  listed(store, "room-1", "room-2");
  expect(store.get(selectRoomAtom)).toBe("room-2");
});

it("test_the_feature_switch_clearing_the_selection_does_not_end_the_watch", () => {
  const store = seat("/f/beta/product", "beta");
  act(() => store.set(selectRoomAtom, "beta-room"));
  act(() => openRoom(store, "alpha", "room-1"));
  act(() => store.set(selectRoomAtom, null));
  act(() => store.set(screenAtom, { feature: "alpha", plan: null }));
  expect(store.get(selectRoomAtom)).toBe("room-1");
});

it("test_go_to_a_chat_the_list_never_holds_stops_waiting", () => {
  const store = seat("/f/alpha/product", "alpha", ["other-room"]);
  fireEvent.click(screen.getByRole("button", { name: "Go" }));
  act(() => vi.advanceTimersByTime(60_000));
  listed(store, "other-room", "room-1");
  expect(store.get(selectRoomAtom)).toBeNull();
});
