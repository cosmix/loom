import { act, cleanup, render, screen, within } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { afterEach, expect, it, vi } from "vitest";

import feature from "@/plan/api/fixtures/comments-feature.json";
import hosted from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { serverInfoAtom } from "@/plan/state/atoms";

import { CommentCount } from "./comment-count";
import { applyCommentsMessageAtom } from "./state";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it("test_render_count_reads_feature_once_for_two_documents_and_announces_changes", async () => {
  const fetch = vi.fn(async () => Response.json(feature));
  vi.stubGlobal("fetch", fetch);
  const store = createStore();
  store.set(serverInfoAtom, serverInfoSchema.parse(hosted));
  const [first, second] = feature.counts;
  render(
    <Provider store={store}>
      <CommentCount feature="alpha" docPath={first.doc_path} />
      <CommentCount feature="alpha" docPath={second.doc_path} />
    </Provider>,
  );
  expect(await screen.findAllByText("1 open comment")).toHaveLength(2);
  expect(fetch).toHaveBeenCalledTimes(1);
  expect(fetch).toHaveBeenCalledWith("/api/comments?feature=alpha", expect.anything());

  act(() => {
    store.set(applyCommentsMessageAtom, {
      type: "comments",
      event: "counts",
      feature: "alpha",
      docs: [],
    });
  });
  for (const status of screen.getAllByRole("status")) {
    expect(within(status).getByText("0 open comments")).toBeTruthy();
  }
});

it("test_render_count_hides_comments_and_skips_loading_in_solo_mode", () => {
  const fetch = vi.fn();
  vi.stubGlobal("fetch", fetch);
  const store = createStore();
  store.set(serverInfoAtom, serverInfoSchema.parse({ ...hosted, hosted: null }));
  const { container } = render(
    <Provider store={store}>
      <CommentCount feature="alpha" docPath={feature.counts[0].doc_path} />
    </Provider>,
  );
  expect(container.childElementCount).toBe(0);
  expect(fetch).not.toHaveBeenCalled();
});
