import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { createStore } from "jotai";
import { Provider } from "jotai/react";
import { MemoryRouter } from "react-router";
import { afterEach, expect, it } from "vitest";

import type { ReviewPanelView } from "@/plan/api/schema-reviews";
import { hostedInfo } from "@/plan/hosted/hosted-core-contracts-kit";
import { featureRolesAtom, roleFeatureAtom, type FeatureRole } from "@/plan/members/role-atoms";
import { ReviewSummary } from "@/plan/reviews/review-summary";
import { serverInfoAtom, youAtom } from "@/plan/state/atoms";

const DOC = "doc/product/alpha/section_01.md";
const ADA = { id: "p-ada", display_name: "Ada Lovelace", email: "ada@example.test" };
const BO = { id: "p-bo", display_name: "Bo Lee", email: "bo@example.test" };
const CY = { id: "p-cy", display_name: "Cy Moore", email: "cy@example.test" };
const OWNER = { id: "p-own", display_name: "Olu Owner", email: "olu@example.test" };

afterEach(cleanup);

type ReviewerFixture = ReviewPanelView["reviewers"][number];

function reviewer(
  person: typeof ADA,
  state: ReviewerFixture["state"],
  version: string | null,
): ReviewerFixture {
  return {
    person,
    state,
    version,
    unrequested: false,
    requested_by: OWNER,
    note: null,
    thread: null,
    at: version ? "2026-12-05T09:00:00Z" : null,
    withdrawn_reason: null,
  };
}

function panel(reviewers: ReviewerFixture[]): ReviewPanelView {
  return { doc_key: DOC, doc_path: DOC, reviewers, open_threads: 0, settled: null };
}

/** Renders the summary for alpha in a hosted store where the signed-in person holds `role`. */
function renderSummary(view: ReviewPanelView, role: FeatureRole) {
  const store = createStore();
  const info = hostedInfo();
  store.set(serverInfoAtom, info);
  store.set(youAtom, info.you);
  store.set(featureRolesAtom, new Map([["alpha", role]]));
  store.set(roleFeatureAtom, "alpha");
  render(
    <Provider store={store}>
      <MemoryRouter>
        <ReviewSummary feature="alpha" panel={view} />
      </MemoryRouter>
    </Provider>,
  );
}

/** The nearest ancestor of `el` whose text names `name`: that reviewer's line. */
function lineOf(el: HTMLElement, name: string): HTMLElement {
  let node: HTMLElement | null = el;
  while (node && !node.textContent?.includes(name)) node = node.parentElement;
  if (!node) throw new Error(`no line names ${name}`);
  return node;
}

it("review summary counts approvals and stale ones apart", async () => {
  const three = panel([
    reviewer(ADA, "approved", "v2"),
    reviewer(BO, "stale", "v1"),
    reviewer(CY, "requested", null),
  ]);
  renderSummary(three, "owner");
  const summary = screen.getByRole("button", { name: /1 of 3 approved · 1 stale/ });
  fireEvent.click(summary);
  const changed = await screen.findByRole("link", { name: /See what changed/ });
  const line = lineOf(changed, BO.display_name);
  expect(line.textContent).toMatch(/Approved on version/);
  expect(line.textContent).not.toContain(ADA.display_name);
  expect(line.textContent).not.toContain(CY.display_name);
  cleanup();

  renderSummary(panel([]), "owner");
  expect(screen.getByRole("button", { name: "Request review" })).toBeTruthy();
  expect(screen.queryByText(/approved/i)).toBeNull();
  cleanup();

  renderSummary(panel([]), "commenter");
  expect(screen.getByRole("button", { name: "Reviews" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Request review" })).toBeNull();
  expect(screen.queryByText(/approved/i)).toBeNull();
});
