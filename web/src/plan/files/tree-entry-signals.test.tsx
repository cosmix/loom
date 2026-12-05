import { act, cleanup, render, screen } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import fixture from "@/plan/api/fixtures/comments-feature.json";
import hosted from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import type { TreeEntry } from "@/plan/api/schema-files";
import { applyCommentsMessageAtom } from "@/plan/comments/state";
import { openQuestionsAtom } from "@/plan/review/live";
import { serverInfoAtom } from "@/plan/state/atoms";

import { EntrySignals } from "./tree-entry-signals";

const entry: TreeEntry = {
  feature: "alpha",
  misplaced: false,
  path: fixture.counts[1].doc_path,
  target: null,
  title: "Second section",
  file_name: "section_02.md",
  kind: "section",
  state: null,
  locked: false,
  gap: false,
  pressure_date: null,
  errors: 0,
  blurb: null,
  children: [],
};

function renderRows(isHosted: boolean) {
  const store = createStore();
  const info = serverInfoSchema.parse(hosted);
  store.set(serverInfoAtom, isHosted ? info : { ...info, hosted: null });
  store.set(openQuestionsAtom, { [fixture.counts[1].doc_path]: 1 });
  const fetch = vi.fn(async () => Response.json(fixture));
  vi.stubGlobal("fetch", fetch);
  render(
    <Provider store={store}>
      <MemoryRouter>
        <EntrySignals entry={entry} />
        <EntrySignals entry={{ ...entry, path: fixture.counts[0].doc_path }} />
      </MemoryRouter>
    </Provider>,
  );
  return { store, fetch };
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it("test_show_distinct_open_comment_counts_beside_questions_and_update_from_push", async () => {
  const { store, fetch } = renderRows(true);
  expect(await screen.findAllByText("1 open comment")).toHaveLength(2);
  const questions = screen.getByRole("link", { name: "Open questions · 1" });
  expect(questions.parentElement?.querySelector('[title="1 open comment"]')).not.toBeNull();
  expect(fetch).toHaveBeenCalledTimes(1);
  expect(fetch).toHaveBeenCalledWith("/api/comments?feature=alpha", expect.anything());

  act(() =>
    store.set(applyCommentsMessageAtom, {
      type: "comments",
      event: "counts",
      feature: "alpha",
      docs: [],
    }),
  );
  expect(screen.getAllByText("0 open comments")).toHaveLength(2);
  expect(screen.getByRole("link", { name: "Open questions · 1" })).toBe(questions);
});

it("test_skip_tree_comment_counts_in_solo_mode", () => {
  const { fetch } = renderRows(false);
  expect(screen.queryByRole("status")).toBeNull();
  expect(fetch).not.toHaveBeenCalled();
});
