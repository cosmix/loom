import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Provider } from "jotai/react";
import { MemoryRouter, Route, Routes } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import { hostedInfo, soloInfo, storeWithServer } from "@/plan/hosted/hosted-core-contracts-kit";

import type { FeatureHistoryPage } from "./api";
import { HistoryPage } from "./history-page";

const REMOVED = "product/demo/removed.md";
const CURRENT = "product/demo/index.md";
const version = {
  id: "removed-version",
  kind: "edit",
  made_at: 1_767_225_600_000,
  people: [],
  added: 2,
  removed: 0,
  checkpoints: 1,
  group: "removed-version",
} as const;

function renderPage(hosted = true) {
  return render(
    <Provider store={storeWithServer(hosted ? hostedInfo() : soloInfo())}>
      <MemoryRouter initialEntries={["/f/demo/history"]}>
        <Routes>
          <Route path="/f/:feature/history" element={<HistoryPage />} />
        </Routes>
      </MemoryRouter>
    </Provider>,
  );
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it("lists removed documents in the feature feed and opens their timeline", async () => {
  const removedVersion = { ...version, people: [] };
  const page = {
    feature: "demo",
    versions: [
      { path: REMOVED, gone: true, version: removedVersion },
      {
        path: CURRENT,
        gone: false,
        version: { ...removedVersion, id: "current", group: "current" },
      },
    ],
    more: false,
  } satisfies FeatureHistoryPage;
  const request = vi.fn((input: string) => {
    const url = new URL(input, "http://localhost");
    if (url.pathname === "/api/history/feature") {
      expect(url.searchParams.get("feature")).toBe("demo");
      return Response.json(page);
    }
    expect(url.pathname).toBe("/api/history");
    expect(url.searchParams.get("path")).toBe(REMOVED);
    return Response.json({ feature: "demo", versions: [removedVersion], more: false });
  });
  vi.stubGlobal("fetch", request);
  renderPage();

  const removed = await screen.findByRole("link", { name: REMOVED });
  expect(screen.getByText("Removed")).toBeTruthy();
  expect(screen.getByRole("link", { name: CURRENT })).toBeTruthy();
  fireEvent.click(removed);
  expect(await screen.findByRole("list", { name: "Document versions" })).toBeTruthy();
  expect(request).toHaveBeenCalledTimes(2);
});

it("does not render a page or request feature history in solo mode", () => {
  const request = vi.fn();
  vi.stubGlobal("fetch", request);
  const { container } = renderPage(false);
  expect(container.childElementCount).toBe(0);
  expect(request).not.toHaveBeenCalled();
});
