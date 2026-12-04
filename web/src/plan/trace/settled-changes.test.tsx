import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { Provider } from "jotai/react";
import { MemoryRouter } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import docFixture from "@/plan/api/fixtures/files-doc.json";
import trace from "@/plan/api/fixtures/trace.json";
import { docRel } from "@/plan/files/address";
import { hostedInfo, storeWithServer } from "@/plan/hosted/hosted-core-contracts-kit";

import { ChangesSinceSettled } from "./settled-changes";

const PLAN = "doc/plans/demo/PLAN-first.md";
const SECTION = "doc/product/demo/section_01.md";
const COMMIT = "abcd1234".repeat(5);

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it("compares a hosted section against the commit that settled its plan", async () => {
  const request = vi.fn(async (input: string) => {
    const url = new URL(input, "http://localhost");
    switch (url.pathname) {
      case "/api/trace/demo":
        return Response.json(trace);
      case "/api/settled-version":
        return Response.json({ commit: COMMIT });
      case "/api/at-commit":
        return Response.json({ path: SECTION, text: "Earlier section." });
      case "/api/doc":
        return Response.json({ ...docFixture, path: SECTION, text: "Current section." });
      default:
        return Response.json({ error: "not_found" }, { status: 404 });
    }
  });
  vi.stubGlobal("fetch", request);
  vi.stubGlobal("matchMedia", () => Object.assign(new EventTarget(), { matches: false }));
  render(
    <Provider store={storeWithServer(hostedInfo())}>
      <MemoryRouter>
        <ChangesSinceSettled settled={PLAN} compare={SECTION} look="inline" />
      </MemoryRouter>
    </Provider>,
  );
  const link = screen.getByRole("link", { name: "See what changed" });
  await waitFor(() => expect(link.getAttribute("aria-disabled")).toBeNull());
  fireEvent.click(link);
  await screen.findByRole("group", { name: `Diff of ${SECTION}` });

  const urls = request.mock.calls.map(([url]) => new URL(url, "http://localhost"));
  const settled = urls.find(({ pathname }) => pathname === "/api/settled-version");
  expect(settled?.searchParams.get("path")).toBe(docRel(PLAN));
  const baseline = urls.find(({ pathname }) => pathname === "/api/at-commit");
  expect(baseline?.searchParams.get("commit")).toBe(COMMIT);
  expect(baseline?.searchParams.get("path")).toBe(SECTION);
});
