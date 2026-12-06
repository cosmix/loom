import { cleanup, render, screen } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { afterEach, describe, expect, it, vi } from "vitest";

import hostedServer from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { authoringAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";

import { WebFetchPane } from "./web-fetch-section";

// Contract `hosted-fetch-pane-shows-commands`: a hosted planner's web fetch pane says who chooses
// the policy, shows the host list only in a mode that uses it, and names the command the operator
// runs to change the setting.

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

/** A hosted planner whose GET /api/web-fetch answers `mode` with the hosts `a.example`. */
function renderHosted(mode: string) {
  const policy = { mode, domains: ["a.example"], revision: 0 };
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => new Response(JSON.stringify(policy), { status: 200 })),
  );
  const store = createStore();
  store.set(serverInfoAtom, serverInfoSchema.parse(hostedServer));
  store.set(youAtom, { public_id: "holder", name: "You" });
  store.set(authoringAtom, {
    holder: { public_id: "holder", name: "Dana", away_since: null, frees_at: null },
  });
  render(
    <Provider store={store}>
      <WebFetchPane />
    </Provider>,
  );
}

describe("the hosted web fetch pane", () => {
  it("hosted fetch pane shows commands", async () => {
    renderHosted("ask");
    expect(
      await screen.findByRole("heading", { name: "Chosen by whoever runs this planner" }),
    ).toBeTruthy();
    expect(screen.getAllByText(/loom config --key plan\.web_fetch_mode/).length).toBeGreaterThan(0);
    expect(screen.queryAllByText(/a\.example/)).toEqual([]);
    expect(screen.queryAllByText(/Set by your operator/)).toEqual([]);
    cleanup();

    renderHosted("only");
    await screen.findByRole("heading", { name: "Chosen by whoever runs this planner" });
    expect(screen.getAllByText("Only listed domains").length).toBeGreaterThan(0);
    expect(screen.getAllByText("a.example").length).toBeGreaterThan(0);
  });
});
