import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { Provider, createStore } from "jotai";
import { MemoryRouter } from "react-router";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { initClient } from "@/plan/api/client";
import docFixture from "@/plan/api/fixtures/files-doc.json";
import { reviewExcerpt } from "./review-excerpt";
import { ReviewExcerpt } from "./step-output";

const path = "doc/plans/codex-PLAN-example.md";

function docReply(text: string) {
  return Response.json({ ...docFixture, path, text, size: text.length });
}

function mount(store = createStore(), current = true, readKey = "run/1") {
  initClient(store);
  const draw = (isCurrent: boolean) => (
    <Provider store={store}>
      <MemoryRouter>
        <ReviewExcerpt path={path} readKey={readKey} current={isCurrent} />
      </MemoryRouter>
    </Provider>
  );
  const view = render(draw(current));
  return { ...view, store, redraw: (isCurrent: boolean) => view.rerender(draw(isCurrent)) };
}

beforeEach(() => {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () =>
      docReply("# Codex review\n\nStage 4 greps for a function no stage creates.\n"),
    ),
  );
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it.each([
  [
    "# Review\n\n## Findings\n\n1. **Stage 4** greps for `replay_queue`.\n2. Second.\n",
    "Stage 4 greps for replay_queue.",
  ],
  [
    "---\ntitle: x\n---\n\nFirst line\nwraps here.\n\nSecond paragraph.\n",
    "First line wraps here.",
  ],
  [
    "```text\nlog output\n```\n\n| a | b |\n| - | - |\n\n> quoted\n\n- The first point\n- The next\n",
    "The first point",
  ],
  ["# Only a heading\n\n---\n", null],
  ["", null],
])("takes the first words of %j", (markdown, expected) => {
  expect(reviewExcerpt(markdown)).toBe(expected);
});

it("cuts a long first paragraph with an ellipsis", () => {
  const excerpt = reviewExcerpt("word ".repeat(200))!;
  expect(excerpt.length).toBeLessThanOrEqual(280);
  expect(excerpt.endsWith("…")).toBe(true);
});

it("cuts a long first paragraph between code points, never inside a surrogate pair", () => {
  const excerpt = reviewExcerpt("😀".repeat(400))!;
  expect(Array.from(excerpt)).toHaveLength(280);
  expect(excerpt.endsWith("😀…")).toBe(true);
  expect(excerpt).not.toMatch(/[\ud800-\udbff](?![\udc00-\udfff])/);
});

it("reads the written review once, quotes its first lines and links the report", async () => {
  const view = mount();

  expect((await screen.findByText(/Stage 4 greps/)).closest("blockquote")).not.toBeNull();
  expect(screen.getByRole("link", { name: "Read the review" }).getAttribute("href")).toBe(
    "/files/plans/codex-PLAN-example.md",
  );
  expect(fetch).toHaveBeenCalledTimes(1);
  expect(String(vi.mocked(fetch).mock.calls[0]![0])).toContain(
    "/api/doc?path=plans%2Fcodex-PLAN-example.md",
  );

  // A second mount of the same stop (a round folded and opened again) asks nothing more.
  view.unmount();
  mount(view.store);
  expect(await screen.findByText(/Stage 4 greps/)).toBeTruthy();
  expect(fetch).toHaveBeenCalledTimes(1);
});

it("asks nothing for a review a later round replaced, and says where the file went", async () => {
  mount(createStore(), false);
  await Promise.resolve();

  expect(fetch).not.toHaveBeenCalled();
  expect(screen.getByText("A later round's review replaced this file.")).toBeTruthy();
  expect(screen.queryByRole("link")).toBeNull();
});

it("keeps the quote it read once a later round's review replaces the file", async () => {
  const view = mount();
  await screen.findByText(/Stage 4 greps/);

  view.redraw(false);

  expect(screen.getByText(/Stage 4 greps/)).toBeTruthy();
  expect(screen.queryByRole("link", { name: "Read the review" })).toBeNull();
  expect(fetch).toHaveBeenCalledTimes(1);
});

it("shows the report alone when the review cannot be read", async () => {
  vi.mocked(fetch).mockResolvedValue(new Response("{}", { status: 500 }));
  const { container } = mount();

  await waitFor(() => expect(fetch).toHaveBeenCalledTimes(1));
  expect(container.querySelector("blockquote")).toBeNull();
  expect(screen.getByRole("link", { name: "Read the review" })).toBeTruthy();
});

it("asks again when a stop mounts after a read failed", async () => {
  vi.mocked(fetch).mockResolvedValueOnce(new Response("{}", { status: 500 }));
  const first = mount();
  await waitFor(() => expect(fetch).toHaveBeenCalledTimes(1));
  await Promise.resolve();
  expect(first.container.querySelector("blockquote")).toBeNull();

  first.unmount();
  mount(first.store);

  expect(await screen.findByText(/Stage 4 greps/)).toBeTruthy();
  expect(fetch).toHaveBeenCalledTimes(2);
});
