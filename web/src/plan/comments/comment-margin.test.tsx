import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { useRef } from "react";
import { MemoryRouter } from "react-router";
import { afterEach, beforeAll, expect, it, vi } from "vitest";

import fixture from "@/plan/api/fixtures/comments-feature.json";
import hostedInfo from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { commentsViewSchema, type ThreadView } from "@/plan/api/schema-comments";
import type { DocView } from "@/plan/api/schema-files";
import { featureRolesAtom } from "@/plan/members/role-atoms";
import { serverInfoAtom } from "@/plan/state/atoms";

import { CommentMargin } from "./comment-margin";

// Cached before the tests run so a lazy boundary resolves on the next microtask.
beforeAll(async () => {
  await import("./hosted-margin");
});

const {
  threads: [thread],
  counts,
} = commentsViewSchema.parse(fixture);
const doc: DocView = {
  feature: "alpha",
  path: thread.doc_path,
  misplaced: false,
  title: "Test document",
  text: "A 🥁 passage",
  hash: "test",
  kind: "section",
  editable: true,
  lock: null,
  sections: [],
  plan: null,
  last_change: null,
  too_large: false,
  truncated: false,
  size: 14,
};

function Reading({ document = doc }: { document?: DocView }) {
  const container = useRef<HTMLDivElement>(null);
  return (
    <CommentMargin doc={document} container={container}>
      <div ref={container} data-doc-container>
        <div className="md">
          <p>
            <span data-src={0}>{document.text}</span>
          </p>
        </div>
      </div>
    </CommentMargin>
  );
}

function reading(width: number, hosted = true, loaded: ThreadView = thread, document = doc) {
  const store = createStore();
  const info = serverInfoSchema.parse(hostedInfo);
  store.set(serverInfoAtom, hosted ? info : { ...info, hosted: null });
  store.set(featureRolesAtom, new Map([["alpha", "commenter"]]));
  vi.stubGlobal("matchMedia", (query: string) => ({
    matches: query === "(min-width: 900px)" && width >= 900,
    media: query,
    addEventListener() {},
    removeEventListener() {},
  }));
  const fetch = vi.fn(async () => Response.json({ threads: [loaded], counts }));
  vi.stubGlobal("fetch", fetch);
  render(
    <Provider store={store}>
      <MemoryRouter>
        <Reading document={document} />
      </MemoryRouter>
    </Provider>,
  );
  return fetch;
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it("test_open_thread_in_margin_at_900_pixels", async () => {
  reading(900);
  fireEvent.click(await screen.findByRole("button", { name: /open comment thread · 🥁/i }));
  const margin = screen.getByRole("complementary", { name: "Comments" });
  expect(within(margin).getByText("Can you clarify this, @Bo?")).toBeTruthy();
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("test_open_sheet_from_count_at_899_pixels_and_restore_focus", async () => {
  reading(899);
  const count = await screen.findByRole("button", { name: "1 open comment" });
  fireEvent.click(count);
  const sheet = screen.getByRole("dialog", { name: "Comments" });
  expect(within(sheet).getByText("Can you clarify this, @Bo?")).toBeTruthy();
  expect(screen.queryByRole("complementary", { name: "Comments" })).toBeNull();
  fireEvent.click(within(sheet).getByRole("button", { name: "Close" }));
  await waitFor(() => expect(document.activeElement).toBe(count));
});

it("test_show_removed_passage_with_original_quote", async () => {
  reading(900, true, {
    ...thread,
    placement: "passage_removed",
    anchors: thread.anchors.map((anchor) => ({
      ...anchor,
      start: null,
      end: null,
      placement: "passage_removed",
    })),
  });
  fireEvent.click(
    await screen.findByRole("button", { name: /open comment thread · passage removed/i }),
  );
  const margin = screen.getByRole("complementary", { name: "Comments" });
  expect(within(margin).getByText("Passage removed")).toBeTruthy();
  expect(within(margin).getByText("🥁")).toBeTruthy();
});

it("test_skip_comments_and_fetching_in_solo_mode", () => {
  const fetch = reading(900, false);
  expect(screen.getByText(doc.text)).toBeTruthy();
  expect(screen.queryByRole("group", { name: "Document comments" })).toBeNull();
  expect(screen.queryByRole("button", { name: /comment/i })).toBeNull();
  expect(fetch).not.toHaveBeenCalled();
});

it("test_read_standalone_threads_by_document_path", async () => {
  const path = "doc/plans/PLAN-demo.md";
  const standalone = { ...doc, path, feature: null, kind: "plan" } as const;
  const fetch = reading(
    900,
    true,
    {
      ...thread,
      doc_path: path,
      feature: "",
      kind: "document",
      anchors: [],
      placement: "document",
    },
    standalone,
  );
  expect(await screen.findByRole("button", { name: "1 open comment" })).toBeTruthy();
  expect(fetch).toHaveBeenCalledWith(
    "/api/comments?feature=&doc=doc%2Fplans%2FPLAN-demo.md",
    expect.anything(),
  );
});

it("test_skip_project_wide_documents_in_hosted_mode", () => {
  const fetch = reading(900, true, thread, {
    ...doc,
    feature: null,
    path: "doc/product/index.md",
    kind: "vision",
  });
  expect(screen.queryByRole("group", { name: "Document comments" })).toBeNull();
  expect(fetch).not.toHaveBeenCalled();
});
