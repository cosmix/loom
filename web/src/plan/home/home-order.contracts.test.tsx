import { act, cleanup, render, screen } from "@testing-library/react";
import { createStore, Provider, type ExtractAtomValue } from "jotai";
import { StrictMode } from "react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import type { ChecklistView } from "@/plan/api/schema";
import { HomeRoute, resetHomeAutoOpen } from "@/plan/home/home";
import * as atoms from "@/plan/state/atoms";

type Drafts = ExtractAtomValue<typeof atoms.kickoffDraftsAtom>;

const drafts: Drafts = [
  {
    session: "11111111-1111-4111-8111-111111111111",
    name: "microvm-test-env",
    size: "feature",
    problem: "Tests need isolation.",
    started_at: "2026-11-04T09:30:00Z",
    updated_at: "2026-11-04T10:50:00Z",
    live: false,
  },
];

const search: ChecklistView = {
  feature: "search",
  pitch: null,
  has_product: true,
  sections: [],
  plans: { listed: 0, total: 0, written: 0, running: 0, done: 0 },
  untested: 0,
  metaplans: [],
  plan_rows: [],
  current: { kind: "step", number: 1 },
  steps: [{ number: 1, name: "Vision", mark: "gap", count: null, label: "Vision" }],
  primary: null,
  secondary: [],
  items: [],
};

beforeEach(() => {
  resetHomeAutoOpen();
  vi.stubGlobal("fetch", vi.fn().mockReturnValue(new Promise(() => {})));
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

/** Home with one feature and one draft, reached by navigation so a lone feature is not auto-opened. */
async function mountHome() {
  const store = createStore();
  store.set(atoms.projectAtom, { checklists: [search], standalone: [], moves: [] });
  store.set(atoms.authoringAtom, { holder: null });
  store.set(atoms.serverInfoAtom, {
    project: "loom",
    project_key: "home-order-contract",
    port: 8080,
    remote: false,
    stopping: false,
    you: { public_id: "reader", name: "Reader" },
    read_only: [],
  });
  store.set(atoms.kickoffDraftsAtom, drafts);
  const router = createMemoryRouter(
    [
      { path: "/", element: <HomeRoute /> },
      { path: "/new", element: <h1>Kickoff conversation</h1> },
      { path: "/f/:feature", element: <h1>Feature screen</h1> },
    ],
    { initialEntries: ["/new"] },
  );
  render(
    <StrictMode>
      <Provider store={store}>
        <RouterProvider router={router} />
      </Provider>
    </StrictMode>,
  );
  await act(async () => router.navigate("/"));
}

function precedes(first: Node, second: Node): boolean {
  return (first.compareDocumentPosition(second) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;
}

it("Home leads with the invitation, then the unfinished drafts, then the feature cards", async () => {
  await mountHome();

  const invitation = await screen.findByRole("link", { name: "Start a conversation" });
  const unfinished = screen.getByRole("heading", { name: "Unfinished" });
  const card = screen.getByRole("link", { name: "search" });

  expect(precedes(invitation, unfinished), "the invitation comes before Unfinished").toBe(true);
  expect(precedes(unfinished, card), "Unfinished comes before the first feature card").toBe(true);
});
