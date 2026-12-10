// The pause line of the pressure dialog follows the server's `pauses_chats`, whatever is on screen.
import { cleanup, render, screen, within } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import { initClient } from "@/plan/api/client";
import hello from "@/plan/api/fixtures/hello.json";
import optionsFixture from "@/plan/api/fixtures/pressure-options.json";
import { screenAtom } from "@/plan/chat/screen";
import { pressureDialogAtom } from "@/plan/offers/actions-pressure";
import { authoringAtom, connectionAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";

import { PressureDialog } from "./pressure-dialog";

const PAUSES = "Pauses your open chats while it runs; they stay listed.";

async function mount(pausesChats: boolean, feature: string | null) {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => Response.json({ ...optionsFixture, pauses_chats: pausesChats })),
  );
  const store = createStore();
  store.set(serverInfoAtom, { ...hello.server, hosted: undefined, read_only: [] });
  store.set(youAtom, hello.you);
  store.set(authoringAtom, { holder: { ...hello.you, away_since: null, frees_at: null } });
  store.set(connectionAtom, { phase: "open", everOpen: true, lastMessageAt: 0 });
  store.set(screenAtom, { feature, plan: null });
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

it("says it pauses the open chats when the server says the run would pause one", async () => {
  const consequences = await mount(true, "alpha");
  expect(consequences.getByText(PAUSES)).toBeTruthy();
  expect(consequences.queryByText(/with its closing write/)).toBeNull();
});

it("says it pauses the open chats of another feature with no feature on screen", async () => {
  const consequences = await mount(true, null);
  expect(consequences.getByText(PAUSES)).toBeTruthy();
});

it("says nothing about pausing when the server says the run pauses no chat", async () => {
  const consequences = await mount(false, "alpha");
  expect(consequences.queryByText(PAUSES)).toBeNull();
});
