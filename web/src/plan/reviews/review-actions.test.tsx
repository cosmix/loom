import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { createStore } from "jotai";
import { Provider } from "jotai/react";
import { MemoryRouter } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import candidates from "@/plan/api/fixtures/reviews-candidates.json";
import frame from "@/plan/api/fixtures/reviews-panel-frame.json";
import { reviewsMessageSchema } from "@/plan/api/schema-reviews";
import { hostedInfo } from "@/plan/hosted/hosted-core-contracts-kit";
import { featureRolesAtom, type FeatureRole } from "@/plan/members/role-atoms";
import { serverInfoAtom, youAtom } from "@/plan/state/atoms";

import { ReviewSummary } from "./review-summary";
import { applyReviewsMessageAtom } from "./state";

const message = reviewsMessageSchema.parse(frame);
const { feature, panel } = message;
const ada = panel.reviewers[0].person;

function openReviews(role: FeatureRole, person = ada) {
  const store = createStore();
  const info = hostedInfo();
  store.set(serverInfoAtom, info);
  store.set(youAtom, { ...info.you, person });
  store.set(featureRolesAtom, new Map([[feature, role]]));
  render(
    <Provider store={store}>
      <MemoryRouter>
        <ReviewSummary feature={feature} panel={panel} />
      </MemoryRouter>
    </Provider>,
  );
  fireEvent.click(screen.getByRole("button", { name: /0 of 3 approved/ }));
  return store;
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it("test_request_review_with_commenter_and_disabled_viewer", async () => {
  const fetchApi = vi.fn(async (_url: string, init?: RequestInit) =>
    Response.json(init?.method === "POST" ? panel : candidates),
  );
  vi.stubGlobal("fetch", fetchApi);
  openReviews("owner");
  fireEvent.click(screen.getByRole("button", { name: "Request review" }));
  const search = screen.getByRole("searchbox", { name: "Search reviewers" });
  fireEvent.change(search, { target: { value: "Ada" } });
  expect(fetchApi).toHaveBeenCalledWith(
    "/api/reviews/candidates?feature=alpha&q=Ada",
    expect.objectContaining({ method: "GET" }),
  );
  const picker = within(screen.getByRole("dialog", { name: "Request review" }));
  const commenter = await picker.findByRole("checkbox", { name: /Ada Lovelace.*commenter/ });
  expect(picker.getByRole("checkbox", { name: /Cy Moore.*viewer/ })).toHaveProperty(
    "disabled",
    true,
  );
  fireEvent.click(commenter);
  fireEvent.change(picker.getByLabelText("Note (optional)"), {
    target: { value: "Please review." },
  });
  fireEvent.click(picker.getByRole("button", { name: "Send review request" }));
  await screen.findByText("Review requested.");
  expect(fetchApi).toHaveBeenLastCalledWith(
    "/api/reviews/request",
    expect.objectContaining({
      method: "POST",
      body: JSON.stringify({
        doc_path: panel.doc_path,
        reviewers: [ada.id],
        note: "Please review.",
      }),
    }),
  );
});

function renderHeading(role: FeatureRole) {
  const store = createStore();
  const info = hostedInfo();
  store.set(serverInfoAtom, info);
  store.set(youAtom, { ...info.you, person: ada });
  store.set(featureRolesAtom, new Map([[feature, role]]));
  render(
    <Provider store={store}>
      <MemoryRouter>
        <ReviewSummary feature={feature} panel={panel} />
      </MemoryRouter>
    </Provider>,
  );
}

it("test_request_review_from_the_heading_opens_the_picker", async () => {
  const fetchApi = vi.fn(async (_url: string, init?: RequestInit) =>
    Response.json(init?.method === "POST" ? panel : candidates),
  );
  vi.stubGlobal("fetch", fetchApi);
  renderHeading("owner");
  const entry = screen.getByRole("button", { name: "Request review" });
  expect(entry.querySelector("svg[aria-hidden='true']")).not.toBeNull();
  fireEvent.click(entry);
  const picker = within(screen.getByRole("dialog", { name: "Request review" }));
  expect(screen.queryByRole("dialog", { name: "Reviews" })).toBeNull();
  const list = await picker.findByRole("list", { name: "Review candidates" });
  const rows = within(list).getAllByRole("listitem");
  expect(rows.map((row) => row.querySelector(".plan-avatar")?.textContent)).toEqual(["AL", "CM"]);
  fireEvent.click(picker.getByRole("checkbox", { name: "Ada Lovelace · commenter" }));
  fireEvent.click(picker.getByRole("button", { name: "Send review request" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(fetchApi).toHaveBeenLastCalledWith(
    "/api/reviews/request",
    expect.objectContaining({
      body: JSON.stringify({ doc_path: panel.doc_path, reviewers: [ada.id] }),
    }),
  );
});

it("test_request_picker_says_when_people_appear", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => Response.json({ candidates: [] })),
  );
  renderHeading("owner");
  fireEvent.click(screen.getByRole("button", { name: "Request review" }));
  const empty = await screen.findByText(/People appear here once they have opened this planner/);
  expect(empty.textContent).toMatch(/^Nobody to ask yet/);
  fireEvent.change(screen.getByRole("searchbox", { name: "Search reviewers" }), {
    target: { value: "Zed" },
  });
  expect((await screen.findByText(/^No matching people/)).textContent).toMatch(
    /opened this planner/,
  );
});

it("test_heading_has_no_request_review_without_the_owner_role", () => {
  renderHeading("editor");
  expect(screen.getByRole("button", { name: /0 of 3 approved/ })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Request review" })).toBeNull();
});

it("test_withdraw_review_as_owner", async () => {
  const first = {
    ...panel.reviewers[0],
    state: "withdrawn",
    withdrawn_reason: "owner",
    version: null,
  };
  const fetchApi = vi.fn(async () =>
    Response.json({
      ...panel,
      reviewers: [first, ...panel.reviewers.slice(1)],
    }),
  );
  vi.stubGlobal("fetch", fetchApi);
  openReviews("owner");
  const withdraw = screen.getByRole("button", {
    name: `Withdraw review request for ${ada.display_name}`,
  });
  fireEvent.click(withdraw);
  await screen.findByText("Review request withdrawn.");
  expect(screen.queryByRole("button", { name: /Withdraw review request for Ada/ })).toBeNull();
  expect(fetchApi).toHaveBeenCalledWith(
    "/api/reviews/withdraw",
    expect.objectContaining({
      method: "POST",
      body: JSON.stringify({ doc_path: panel.doc_path, reviewer: ada.id }),
    }),
  );
});

it("test_request_changes_with_required_comment_and_retry_key", async () => {
  const fetchApi = vi.fn(async (_url: string, _init?: RequestInit) => Response.json(panel));
  fetchApi.mockRejectedValueOnce(new Error("Connection lost"));
  vi.stubGlobal("fetch", fetchApi);
  openReviews("commenter");
  expect(screen.queryByRole("button", { name: "Request review" })).toBeNull();
  expect(screen.queryByRole("button", { name: /^Withdraw/ })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Request changes" }));
  const dialog = within(screen.getByRole("dialog", { name: "Request changes" }));
  const submit = dialog.getByRole("button", { name: "Send change request" });
  fireEvent.change(dialog.getByLabelText("Comment (required)"), { target: { value: "   " } });
  expect(submit).toHaveProperty("disabled", true);
  expect(fetchApi).not.toHaveBeenCalled();
  fireEvent.change(dialog.getByLabelText("Comment (required)"), {
    target: { value: "Clarify the scope." },
  });
  fireEvent.click(submit);
  expect((await dialog.findByRole("alert")).textContent).toBe("Connection lost");
  fireEvent.click(dialog.getByRole("button", { name: "Close" }));
  fireEvent.click(screen.getByRole("button", { name: "Request changes" }));
  fireEvent.click(screen.getByRole("button", { name: "Send change request" }));
  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Request changes" })).toBeNull());
  expect(fetchApi.mock.calls.map(([url]) => url)).toEqual([
    "/api/reviews/answer",
    "/api/reviews/answer",
  ]);
  const [first, second] = fetchApi.mock.calls.map(([, init]) => JSON.parse(String(init?.body)));
  expect(first).toEqual({
    doc_path: panel.doc_path,
    verdict: "changes",
    body: "Clarify the scope.",
    client_id: expect.any(String),
  });
  expect(second).toEqual(first);
});

it("test_approve_the_version_shown_when_the_dialog_opened", async () => {
  const fetchApi = vi.fn(async (_url: string, _init?: RequestInit) => Response.json(panel));
  vi.stubGlobal("fetch", fetchApi);
  const store = openReviews("commenter");
  fireEvent.click(screen.getByRole("button", { name: "Approve" }));
  const dialog = within(screen.getByRole("dialog", { name: "Approve" }));
  act(() =>
    store.set(applyReviewsMessageAtom, {
      ...message,
      panel: { ...panel, current_version: "4".repeat(40) },
    }),
  );
  fireEvent.change(dialog.getByLabelText("Note (optional)"), {
    target: { value: "Approved scope." },
  });
  fireEvent.click(dialog.getByRole("button", { name: "Approve version" }));
  await screen.findByText("Version approved.");
  expect(JSON.parse(String(fetchApi.mock.calls[0][1]?.body))).toEqual({
    doc_path: panel.doc_path,
    verdict: "approve",
    version: panel.current_version,
    client_id: expect.any(String),
    note: "Approved scope.",
  });
});

it("test_approve_the_compared_version_and_show_a_stale_response", async () => {
  const from = panel.reviewers[0].version!;
  const to = panel.current_version!;
  const fetchApi = vi.fn(async (_url: string, init?: RequestInit) =>
    init?.method === "POST"
      ? Response.json(
          { error: "changed_version", message: "The document changed again." },
          { status: 409 },
        )
      : Response.json({
          feature,
          from,
          to,
          before: "# Before",
          after: "# After",
          passages: [],
          contributors: [],
        }),
  );
  vi.stubGlobal("fetch", fetchApi);
  openReviews("editor");
  const reviewers = within(screen.getByRole("list", { name: "Reviewers" }));
  const [own, other] = reviewers.getAllByRole("link", { name: "See what changed" });
  expect(other.getAttribute("href")).toContain("diff=head");
  fireEvent.click(own);
  const comparison = within(screen.getByRole("dialog", { name: "What changed" }));
  const approve = await comparison.findByRole("button", { name: "Approve this version" });
  const query = new URLSearchParams({ path: panel.doc_path.slice(4), from, to });
  expect(fetchApi).toHaveBeenCalledWith(`/api/history/compare?${query}`, expect.anything());
  fireEvent.click(approve);
  expect((await comparison.findByRole("alert")).textContent).toBe("The document changed again.");
  expect(fetchApi.mock.calls[1][0]).toBe("/api/reviews/answer");
  expect(JSON.parse(String(fetchApi.mock.calls[1][1]?.body))).toEqual({
    doc_path: panel.doc_path,
    verdict: "approve",
    version: to,
    client_id: expect.any(String),
  });
});
