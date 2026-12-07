import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import fixture from "@/plan/api/fixtures/comments-feature.json";
import hosted from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { commentsViewSchema, type ThreadView } from "@/plan/api/schema-comments";
import { sourceHref } from "@/plan/feature/source-href";
import { featureRolesAtom } from "@/plan/members/role-atoms";
import { serverInfoAtom } from "@/plan/state/atoms";

import { FeatureComments } from "./feature-comments";

const {
  threads: [original],
  counts,
} = commentsViewSchema.parse(fixture);

function thread(id: string, day: number): ThreadView {
  return {
    ...original,
    id,
    last_activity_at: `2026-11-${day}T10:00:00Z`,
    comments: [{ ...original.comments[0], id: `comment-${id}`, body: `Words of ${id}` }],
  };
}

const threads = [thread("a-first", 24), thread("b-second", 25), thread("c-third", 26)];

/** The feature's sheet, open, for a signed-in owner; resolving a thread answers with it resolved. */
async function openSheet() {
  const store = createStore();
  const info = serverInfoSchema.parse(hosted);
  store.set(serverInfoAtom, { ...info, you: { ...info.you, person: original.created_by } });
  store.set(featureRolesAtom, new Map([["alpha", "owner"]]));
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string) => {
      const target = threads[1];
      return String(url).includes("/resolve")
        ? Response.json({ thread: { ...target, state: "resolved" } })
        : Response.json({ threads, counts });
    }),
  );
  render(
    <Provider store={store}>
      <MemoryRouter>
        <FeatureComments feature="alpha" />
      </MemoryRouter>
    </Provider>,
  );
  fireEvent.click(screen.getByRole("button", { name: "Comments" }));
  await screen.findByText("Words of b-second");
  return within(screen.getByRole("dialog", { name: "Comments" }));
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it("test_open_one_composer_at_a_time_in_a_panel", async () => {
  const panel = await openSheet();
  const [first, second] = panel.getAllByRole("article");
  fireEvent.click(within(first).getByRole("button", { name: "Reply" }));
  expect(panel.getAllByRole("button", { name: "Post reply" })).toHaveLength(1);

  fireEvent.click(within(second).getAllByRole("button", { name: /^Edit comment by / })[0]);
  expect(panel.queryByRole("button", { name: "Post reply" })).toBeNull();
  expect(within(second).getByRole("button", { name: "Save" })).toBeTruthy();
  expect(panel.getAllByRole("textbox")).toHaveLength(1);

  fireEvent.click(within(first).getByRole("button", { name: "Reply" }));
  expect(panel.queryByRole("button", { name: "Save" })).toBeNull();
  expect(panel.getAllByRole("textbox")).toHaveLength(1);
});

it("test_escape_cancels_the_composer_before_it_closes_the_sheet", async () => {
  const panel = await openSheet();
  fireEvent.click(within(panel.getAllByRole("article")[0]).getByRole("button", { name: "Reply" }));
  fireEvent.keyDown(panel.getByRole("textbox", { name: "Reply" }), { key: "Escape" });
  expect(panel.queryByRole("textbox")).toBeNull();
  expect(screen.getByRole("dialog", { name: "Comments" })).toBeTruthy();

  fireEvent.keyDown(panel.getAllByRole("article")[0], { key: "Escape" });
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
});

it("test_resolving_under_the_open_filter_announces_and_focuses_the_next_thread", async () => {
  const panel = await openSheet();
  const second = panel.getAllByRole("article")[1];
  const resolve = within(second).getByRole("button", { name: "Resolve" });
  resolve.focus();
  await act(async () => fireEvent.click(resolve));
  await waitFor(() => expect(panel.getAllByRole("article")).toHaveLength(2));
  expect(panel.getByText("Thread resolved")).toBeTruthy();
  expect(document.activeElement).toBe(panel.getAllByRole("article")[1]);
  expect((document.activeElement as HTMLElement).dataset.threadId).toBe("c-third");
});

it("test_document_link_opens_the_source_in_its_feature_and_closes_the_sheet", async () => {
  const panel = await openSheet();
  const link = panel.getAllByRole("link")[0];
  expect(link.getAttribute("href")).toBe(sourceHref(original.doc_path));
  fireEvent.click(link);
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
});
