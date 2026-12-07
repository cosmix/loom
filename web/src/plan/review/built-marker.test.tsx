import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { Provider, createStore } from "jotai";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { BuiltMarker } from "./built-marker";
import { hashesAtom } from "./live";

const section = "doc/product/section_01.md";
const builtUrl = "/api/built?section=product%2Fsection_01.md";
const notes = {
  notes: [{ kind: "changed_after", slug: "feat-review", built: "2026-10-17", base_commit: "base" }],
};
const words = "Changed after feat-review was built";
let builtCalls: number;
let gate: Promise<void> | null;

beforeEach(() => {
  builtCalls = 0;
  gate = null;
  vi.stubGlobal(
    "fetch",
    vi.fn(async (input: string) => {
      if (input !== builtUrl) return new Response("{}", { status: 404 });
      builtCalls += 1;
      if (builtCalls > 1) await gate;
      return new Response(JSON.stringify(notes));
    }),
  );
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

function mount() {
  const store = createStore();
  store.set(hashesAtom, { head: "c1", docs: { [section]: "one" } });
  render(
    <Provider store={store}>
      <BuiltMarker section={section} />
    </Provider>,
  );
  return store;
}

it("says what changed after the build in words, with nothing to press", async () => {
  mount();
  await screen.findByText(words);
  expect(screen.queryByRole("link")).toBeNull();
  expect(screen.queryByRole("button")).toBeNull();
  expect(screen.getByText(words).closest("a, button")).toBeNull();
});

it("a hashes change keeps the marker on show while the refetch is pending", async () => {
  const store = mount();
  await screen.findByText(words);
  let release: () => void = () => {};
  gate = new Promise<void>((resolve) => (release = resolve));

  act(() => store.set(hashesAtom, { head: "c1", docs: { [section]: "two" } }));

  await waitFor(() => expect(builtCalls).toBe(2));
  expect(screen.getByText(words)).toBeTruthy();
  expect(screen.queryByRole("status")).toBeNull();
  await act(async () => release());
  expect(screen.getByText(words)).toBeTruthy();
});

const PLAN = "doc/plans/feat-review/IN_PROGRESS-PLAN-feat-review.md";

it("asks again when a plan document changes, since a note reads the plans and their reviews", async () => {
  const store = mount();
  await screen.findByText(words);

  act(() => store.set(hashesAtom, { head: "c1", docs: { [section]: "one", [PLAN]: "started" } }));

  await waitFor(() => expect(builtCalls).toBe(2));
  act(() => store.set(hashesAtom, { head: "c1", docs: { [section]: "one", [PLAN]: "edited" } }));
  await waitFor(() => expect(builtCalls).toBe(3));
});

it("does not ask again for a hashes answer that says what the last one did", async () => {
  const store = mount();
  await screen.findByText(words);

  act(() => store.set(hashesAtom, { head: "c1", docs: { [section]: "one" } }));
  await act(async () => {});

  expect(builtCalls).toBe(1);
});
