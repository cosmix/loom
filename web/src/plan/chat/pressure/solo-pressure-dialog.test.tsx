// The pressure dialog on a solo feature with an open chat: the run pauses it and ends none.
import { cleanup, render, screen, within } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import { initClient } from "@/plan/api/client";
import hello from "@/plan/api/fixtures/hello.json";
import optionsFixture from "@/plan/api/fixtures/pressure-options.json";
import type { ChatRow } from "@/plan/api/schema-rooms";
import { roomListsAtom } from "@/plan/chat/room-model";
import { screenAtom } from "@/plan/chat/screen";
import { pressureDialogAtom } from "@/plan/offers/actions-pressure";
import { authoringAtom, connectionAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";

import { PressureDialog } from "./pressure-dialog";

const PAUSES = "Pauses your open chats while it runs; they stay listed.";

function row(state: ChatRow["state"]): ChatRow {
  const at = "2026-12-03T09:00:00Z";
  const local = { id: "local", display_name: "Ada" };
  return {
    id: "chat-a",
    feature: "alpha",
    name: "Chat",
    offer: null,
    state,
    people: [],
    started_by: local,
    started_at: at,
    last_message_at: at,
    last_message: null,
    ended_by: null,
    ended_at: null,
  };
}

async function mount(state: ChatRow["state"]) {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => Response.json(optionsFixture)),
  );
  const store = createStore();
  store.set(serverInfoAtom, { ...hello.server, hosted: undefined, read_only: [] });
  store.set(youAtom, hello.you);
  store.set(authoringAtom, { holder: { ...hello.you, away_since: null, frees_at: null } });
  store.set(connectionAtom, { phase: "open", everOpen: true, lastMessageAt: 0 });
  store.set(screenAtom, { feature: "alpha", plan: null });
  store.set(roomListsAtom, new Map([["alpha", [row(state)]]]));
  store.set(pressureDialogAtom, { open: true, plan: "doc/plans/PLAN-example.md" });
  initClient(store);
  render(
    <Provider store={store}>
      <MemoryRouter>
        <PressureDialog />
      </MemoryRouter>
    </Provider>,
  );
  return within(await screen.findByRole("list", { name: "Consequences" }));
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it("the pressure dialog says it pauses the open chats", async () => {
  const consequences = await mount("idle");
  expect(consequences.getByText(PAUSES)).toBeTruthy();
  expect(consequences.queryByText(/with its closing write/)).toBeNull();
});

it("says nothing about pausing when every chat of the feature has ended", async () => {
  const consequences = await mount("ended");
  expect(consequences.queryByText(PAUSES)).toBeNull();
});
