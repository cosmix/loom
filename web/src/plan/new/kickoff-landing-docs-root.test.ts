import { cleanup, render, waitFor } from "@testing-library/react";
import { Provider, createStore, useAtomValue } from "jotai";
import { createElement } from "react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import serverInfoFixture from "@/plan/api/fixtures/server-info.json";
import { serverInfoSchema, type StandalonePlanView } from "@/plan/api/schema";
import type { KickoffView } from "@/plan/api/schema-kickoff";
import { resetKickoffLanding, useKickoffLanding } from "@/plan/new/kickoff-landing";
import { kickoffAtom, projectAtom, serverInfoAtom } from "@/plan/state/atoms";
import { store as liveStore } from "@/state/store";

const plan: StandalonePlanView = {
  slug: "x",
  path: "my.docs/plans/PLAN-x.md",
  title: "X",
  state: "written",
  last_change: null,
  pressure_date: null,
  has_summary: false,
};

function viewFor(target: string): KickoffView {
  return {
    session: "kickoff-session",
    target,
    shape: {
      size: "plan",
      name: "x",
      proposal: false,
      problem: "Land on the plan",
      decisions: [],
      questions: [],
      sections: [],
    },
  };
}

function Landing() {
  useKickoffLanding(useAtomValue(kickoffAtom));
  return null;
}

/** Mount the hook for `target` with the standalone plan already published. */
function mount(target: string) {
  const store = createStore();
  store.set(kickoffAtom, viewFor(target));
  store.set(projectAtom, { checklists: [], standalone: [plan], moves: [] });
  const router = createMemoryRouter([{ path: "*", element: createElement(Landing) }], {
    initialEntries: ["/new"],
  });
  render(createElement(Provider, { store }, createElement(RouterProvider, { router })));
  return router;
}

beforeEach(() => {
  resetKickoffLanding();
  liveStore.set(
    serverInfoAtom,
    serverInfoSchema.parse({ ...serverInfoFixture, docs_root: "my.docs" }),
  );
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  liveStore.set(serverInfoAtom, null);
});

it("lands on a plan under the configured docs root", async () => {
  const router = mount("my.docs/plans/PLAN-x.md");
  await waitFor(() => expect(router.state.location.pathname).toBe("/files/plans/PLAN-x.md"));
});

it.each(["myXdocs/plans/PLAN-x.md", "doc/plans/PLAN-x.md"])(
  "does not land on a target outside the docs root: %s",
  async (target) => {
    const router = mount(target);
    // The hook acts in an effect on mount; give a wrong landing the chance to happen.
    await waitFor(() => expect(router.state.location.pathname).toBe("/new"));
    await Promise.resolve();
    expect(router.state.location.pathname).toBe("/new");
  },
);
