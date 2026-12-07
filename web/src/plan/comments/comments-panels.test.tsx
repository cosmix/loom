import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import type { ReactNode } from "react";
import { MemoryRouter } from "react-router";
import { afterEach, beforeAll, expect, it, vi } from "vitest";

import fixture from "@/plan/api/fixtures/comments-feature.json";
import hosted from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { commentsViewSchema, type ThreadView } from "@/plan/api/schema-comments";
import type { DocView } from "@/plan/api/schema-files";
import { serverInfoAtom } from "@/plan/state/atoms";

import { CommentMargin } from "./comment-margin";
import { FeatureComments } from "./feature-comments";
import { applyCommentsMessageAtom } from "./state";

// Cached before the tests run so a lazy boundary resolves on the next microtask.
beforeAll(async () => {
  await import("./hosted-margin");
});

const {
  threads: [original],
  counts,
} = commentsViewSchema.parse(fixture);
const other = { ...original.created_by, id: "p-bo", display_name: "Bo" };

function thread(id: string, day: number, patch: Partial<ThreadView> = {}): ThreadView {
  return {
    ...original,
    ...patch,
    id,
    last_activity_at: `2026-11-${day}T10:00:00Z`,
    comments: [
      {
        ...original.comments[0],
        id: `comment-${id}`,
        body: id,
        author: patch.created_by ?? original.created_by,
        mentions: ["p-ada"],
      },
    ],
  };
}

function renderComments(element: ReactNode, threads: ThreadView[], isHosted = true) {
  const store = createStore();
  const info = serverInfoSchema.parse(hosted);
  store.set(serverInfoAtom, {
    ...info,
    hosted: isHosted ? info.hosted : null,
    you: { ...info.you, person: original.created_by },
  });
  const fetch = vi.fn(async () => Response.json({ threads, counts }));
  vi.stubGlobal("fetch", fetch);
  const renderResult = render(
    <Provider store={store}>
      <MemoryRouter>{element}</MemoryRouter>
    </Provider>,
  );
  return { ...renderResult, store, fetch };
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it("test_filter_feature_threads_by_status_mentions_and_creator_in_document_order", async () => {
  const newer = thread("Newest", 27, { created_by: other, doc_path: counts[1].doc_path });
  const older = thread("Older", 24);
  const resolved = thread("Already resolved", 26, {
    state: "resolved",
    placement: "document_removed",
    doc_path: "doc/product/alpha/removed.md",
  });
  const { store, fetch } = renderComments(<FeatureComments feature="alpha" />, [
    older,
    resolved,
    newer,
  ]);
  expect(fetch).toHaveBeenCalledWith("/api/comments?feature=alpha", expect.anything());
  const button = screen.getByRole("button", { name: "Comments" });
  fireEvent.click(button);
  const panel = within(screen.getByRole("dialog", { name: "Comments" }));
  await panel.findByText("Newest");
  const status = within(panel.getByRole("group", { name: "Status" }));
  // Grouped by document, in path order: section_01's thread before section_02's.
  const [first, second] = panel.getAllByRole("article");
  expect(first.contains(panel.getByText("Older"))).toBe(true);
  expect(second.contains(panel.getByText("Newest"))).toBe(true);
  expect(panel.queryByText("Already resolved")).toBeNull();

  fireEvent.click(status.getByRole("button", { name: "Resolved" }));
  expect(panel.getByText("Already resolved")).toBeTruthy();
  expect(panel.getByText("Document removed")).toBeTruthy();
  expect(panel.queryByText("Older")).toBeNull();

  fireEvent.click(status.getByRole("button", { name: "All" }));
  expect(panel.getAllByRole("article")).toHaveLength(3);
  act(() =>
    store.set(applyCommentsMessageAtom, {
      type: "comments",
      event: "thread",
      feature: "alpha",
      thread: { ...older, comments: [{ ...older.comments[0], deleted: true }] },
    }),
  );
  fireEvent.click(panel.getByRole("checkbox", { name: "Mentions me" }));
  expect(panel.getByText("2 threads shown")).toBeTruthy();
  fireEvent.click(panel.getByRole("checkbox", { name: "Mine" }));
  expect(panel.getByText("1 thread shown")).toBeTruthy();
  expect(panel.getByText("Already resolved")).toBeTruthy();
  expect(panel.queryByText("Newest")).toBeNull();

  act(() =>
    store.set(applyCommentsMessageAtom, {
      type: "comments",
      event: "thread_gone",
      feature: "alpha",
      id: resolved.id,
    }),
  );
  expect(panel.getByText("No matching threads.")).toBeTruthy();
  fireEvent.click(panel.getByRole("button", { name: "Show all threads" }));
  expect(panel.getAllByRole("article")).toHaveLength(2);
  fireEvent.click(panel.getByRole("button", { name: "Close" }));
  await waitFor(() => expect(document.activeElement).toBe(button));
  expect(fetch).toHaveBeenCalledTimes(1);
});

it("test_filter_document_panel_keeps_only_threads_on_this_document", async () => {
  vi.stubGlobal("matchMedia", (query: string) => ({
    matches: query === "(min-width: 900px)",
    media: query,
    addEventListener() {},
    removeEventListener() {},
  }));
  const doc = {
    feature: "alpha",
    path: counts[1].doc_path,
    misplaced: false,
    title: "Test document",
    text: "",
    hash: "test",
    kind: "section",
    editable: true,
    lock: null,
    sections: [],
    plan: null,
    last_change: null,
    too_large: false,
    truncated: false,
    size: 0,
  } satisfies DocView;
  const open = thread("This document", 25);
  const resolved = thread("Resolved here", 26, { state: "resolved" });
  const unrelated = thread("Another document", 27, { state: "resolved", anchors: [] });
  renderComments(<CommentMargin doc={doc} />, [open, resolved, unrelated]);
  fireEvent.click(await screen.findByRole("button", { name: "1 open comment" }));
  const panel = within(screen.getByRole("complementary", { name: "Comments" }));
  expect(panel.getByText("This document")).toBeTruthy();
  fireEvent.click(
    within(panel.getByRole("group", { name: "Status" })).getByRole("button", { name: "Resolved" }),
  );
  expect(panel.getAllByRole("article")).toHaveLength(1);
  expect(panel.getByText("Resolved here")).toBeTruthy();
  expect(panel.queryByText("Another document")).toBeNull();
});

it("test_hide_feature_comments_in_solo_mode", () => {
  const { container, fetch } = renderComments(<FeatureComments feature="alpha" />, [], false);
  expect(container.childElementCount).toBe(0);
  expect(fetch).not.toHaveBeenCalled();
});
