import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { createStore } from "jotai";
import { Provider } from "jotai/react";
import { MemoryRouter } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import candidates from "@/plan/api/fixtures/reviews-candidates.json";
import frame from "@/plan/api/fixtures/reviews-panel-frame.json";
import preview from "@/plan/api/fixtures/reviews-settle-preview.json";
import snapshot from "@/plan/api/fixtures/reviews-settle-snapshot.json";
import hosted from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import {
  reviewCandidatesSchema,
  reviewsMessageSchema,
  settlePreviewSchema,
  settleSnapshotViewSchema,
} from "@/plan/api/schema-reviews";
import { featureRolesAtom, type FeatureRole } from "@/plan/members/role-atoms";
import { serverInfoAtom } from "@/plan/state/atoms";

import { ReviewSummary } from "./review-summary";
import { applyReviewsMessageAtom } from "./state";

const message = reviewsMessageSchema.parse(frame);
const { feature, doc_path: path, panel } = message;

function renderEntry(role: FeatureRole, options: { load?: boolean; solo?: boolean } = {}) {
  const store = createStore();
  const info = serverInfoSchema.parse(hosted);
  store.set(serverInfoAtom, options.solo ? { ...info, hosted: null } : info);
  store.set(featureRolesAtom, new Map([[feature, role]]));
  render(
    <Provider store={store}>
      <MemoryRouter>
        {options.load ? (
          <ReviewSummary feature={feature} docPath={path} />
        ) : (
          <ReviewSummary feature={feature} panel={panel} />
        )}
      </MemoryRouter>
    </Provider>,
  );
  return store;
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it("test_parse_review_wire_fixtures", () => {
  expect(message).toEqual(frame);
  expect(reviewCandidatesSchema.parse(candidates)).toEqual(candidates);
  expect(settlePreviewSchema.parse(preview)).toEqual(preview);
  expect(settleSnapshotViewSchema.parse(snapshot)).toEqual(snapshot);
  const invalid = { ...frame, panel: { ...panel, open_threads: -1 } };
  expect(reviewsMessageSchema.safeParse(invalid).success).toBe(false);
});

it("test_show_review_history_and_the_comparison_baseline", () => {
  renderEntry("viewer");
  fireEvent.click(screen.getByRole("button", { name: /0 of 3 approved/ }));
  const rows = within(screen.getByRole("list", { name: "Reviewers" })).getAllByRole("listitem");
  const stale = within(rows[0]);
  const link = stale.getByRole("link", { name: "See what changed" });
  const href = new URL(link.getAttribute("href") ?? "", "https://planner.example.test");
  expect(href.searchParams.get("from")).toBe(panel.reviewers[0].version);
  expect(href.searchParams.get("to")).toBe(panel.current_version);
  fireEvent.click(stale.getByRole("button", { name: "Answer history" }));
  expect(stale.getByText(/Requested changes on version/)).toBeTruthy();
  expect(within(rows[1]).getByText(/document changed since/)).toBeTruthy();
  expect(within(rows[2]).getByText("withdrawn: can no longer comment")).toBeTruthy();
});

it("test_keep_socket_panel_when_the_initial_read_returns_late", async () => {
  let reply!: (response: Response) => void;
  const fetchPanel = vi.fn(
    () =>
      new Promise<Response>((resolve) => {
        reply = resolve;
      }),
  );
  vi.stubGlobal("fetch", fetchPanel);
  const store = renderEntry("owner", { load: true });
  const params = new URLSearchParams({ feature, doc: path });
  expect(fetchPanel).toHaveBeenCalledWith(`/api/reviews?${params}`, expect.anything());
  expect(screen.getByRole("button", { name: "Request review" })).toBeTruthy();
  expect(screen.getByRole("button", { name: "Reviews" })).toBeTruthy();
  act(() => store.set(applyReviewsMessageAtom, message));
  await act(async () => reply(Response.json({ ...panel, reviewers: [] })));
  expect(screen.getByRole("button", { name: /0 of 3 approved · 1 stale/ })).toBeTruthy();
  // Asking again stays in reach once reviewers exist.
  expect(screen.getByRole("button", { name: "Request review" })).toBeTruthy();
});

it("test_hide_review_summary_in_solo_mode", () => {
  const fetchPanel = vi.fn();
  vi.stubGlobal("fetch", fetchPanel);
  renderEntry("owner", { load: true, solo: true });
  expect(screen.queryByRole("button")).toBeNull();
  expect(fetchPanel).not.toHaveBeenCalled();
});

it("test_show_who_settled_and_how_long_ago", () => {
  vi.useFakeTimers({ now: Date.parse("2026-12-08T09:00:00Z"), toFake: ["Date"] });
  try {
    const settled = {
      by: { id: "p-dana", display_name: "Dana Reyes" },
      at: "2026-12-05T09:00:00Z",
      version: "3333333333333333333333333333333333333333",
    };
    const store = createStore();
    store.set(serverInfoAtom, serverInfoSchema.parse(hosted));
    store.set(featureRolesAtom, new Map([[feature, "viewer"]]));
    render(
      <Provider store={store}>
        <MemoryRouter>
          <ReviewSummary feature={feature} panel={{ ...panel, settled }} />
        </MemoryRouter>
      </Provider>,
    );
    const line = screen.getByRole("status");
    expect(line.textContent).toBe("Settled by Dana Reyes · 3 d ago");
    expect(line.querySelector("time")?.getAttribute("datetime")).toBe(settled.at);
  } finally {
    vi.useRealTimers();
  }
});
