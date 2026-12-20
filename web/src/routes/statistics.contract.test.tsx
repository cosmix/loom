import { cleanup, render, screen } from "@testing-library/react";
import { createStore } from "jotai";
import { Provider } from "jotai/react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";

import snapshotFixture from "@/api/fixtures/snapshot.json";
import statisticsFixture from "@/api/fixtures/statistics.json";
import { snapshotSchema } from "@/api/schema";
import * as router from "@/router";
import { applySnapshot } from "@/state/apply";

const snapshot = snapshotSchema.parse(snapshotFixture);

function stubStatisticsFetch() {
  const fetchSpy = vi.fn(async (input: RequestInfo | URL) =>
    String(input).endsWith("/api/statistics")
      ? new Response(JSON.stringify(statisticsFixture), {
          status: 200,
          headers: { "content-type": "application/json; charset=utf-8" },
        })
      : new Response(JSON.stringify({ error: "not found" }), { status: 404 }),
  );
  vi.stubGlobal("fetch", fetchSpy);
  return fetchSpy;
}

/// True for the innermost element whose whole text matches `pattern`, so a
/// line split across inline children still matches once.
function innermostText(pattern: RegExp) {
  return (_: string, element: Element | null) =>
    element !== null &&
    pattern.test(element.textContent ?? "") &&
    Array.from(element.children).every((child) => !pattern.test(child.textContent ?? ""));
}

// The router loads the page on first visit. Loading it here keeps a busy machine from spending
// the test's 1 s `findBy` budget on module transforms.
beforeAll(async () => {
  await import("@/routes/statistics");
}, 30_000);

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe("statistics route contract", () => {
  it("the statistics route renders the archive plan count from the dashboard router", async () => {
    const fetchSpy = stubStatisticsFetch();
    const store = createStore();
    applySnapshot(store, snapshot);
    const memory = createMemoryRouter(router.routes, { initialEntries: ["/statistics?range=all"] });

    render(
      <Provider store={store}>
        <RouterProvider router={memory} />
      </Provider>,
    );

    expect(await screen.findByRole("heading", { level: 2, name: "Statistics" })).toBeTruthy();
    expect(await screen.findByText(innermostText(/^3 plans active across 6 hours/))).toBeTruthy();
    expect(fetchSpy.mock.calls.some(([input]) => String(input).endsWith("/api/statistics"))).toBe(
      true,
    );
  });
});
