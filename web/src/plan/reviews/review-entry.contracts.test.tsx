import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { createStore } from "jotai";
import { Provider } from "jotai/react";
import { MemoryRouter } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import candidates from "@/plan/api/fixtures/reviews-candidates.json";
import type { ReviewPanelView } from "@/plan/api/schema-reviews";
import { hostedInfo } from "@/plan/hosted/hosted-core-contracts-kit";
import { featureRolesAtom, roleFeatureAtom } from "@/plan/members/role-atoms";
import { ReviewSummary } from "@/plan/reviews/review-summary";
import { serverInfoAtom, youAtom } from "@/plan/state/atoms";

const DOC = "doc/product/alpha/section_01.md";
const ADA = { id: "p-ada", display_name: "Ada Lovelace", email: "ada@example.test" };
const OWNER = { id: "p-own", display_name: "Olu Owner", email: "olu@example.test" };

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

/** A section on alpha where Ada was already asked for a review and has not answered. */
const requested: ReviewPanelView = {
  doc_key: DOC,
  doc_path: DOC,
  reviewers: [
    {
      person: ADA,
      state: "requested",
      version: null,
      unrequested: false,
      requested_by: OWNER,
      note: null,
      thread: null,
      at: null,
      withdrawn_reason: null,
    },
  ],
  open_threads: 0,
  settled: null,
};

it("request_review_stays_visible_once_someone_was_asked", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => Response.json(candidates)),
  );
  const store = createStore();
  const info = hostedInfo();
  store.set(serverInfoAtom, info);
  store.set(youAtom, info.you);
  store.set(featureRolesAtom, new Map([["alpha", "owner"]]));
  store.set(roleFeatureAtom, "alpha");
  render(
    <Provider store={store}>
      <MemoryRouter>
        <ReviewSummary feature="alpha" panel={requested} />
      </MemoryRouter>
    </Provider>,
  );
  expect(screen.queryByRole("dialog")).toBeNull();
  const request = screen.getByRole("button", { name: "Request review" });
  fireEvent.click(request);
  expect(await screen.findByLabelText("Search reviewers")).toBeTruthy();
});
