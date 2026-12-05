import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import hostedFixture from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { applyInboxMessageAtom, useInboxFeed } from "@/plan/inbox/state";
import { roleFeatureAtom } from "@/plan/members/role-atoms";
import { activeFeatureAtom, planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { ChangedSinceControl } from "./changed-since";
import { ChangesPage } from "./changes-page";

const path = "doc/product/alpha/index.md";
const added = "doc/product/alpha/new.md";
const removed = "doc/product/alpha/removed.md";
const rows = [
  { doc_key: "index", doc_path: path, from: "before", to: "after" },
  { doc_key: "new", doc_path: added, from: null, to: "created" },
  { doc_key: "removed", doc_path: removed, from: "removed-at", to: null },
];

function Feed() {
  useInboxFeed(true);
  return null;
}

function mount(handle: (url: string, init?: RequestInit) => Response | Promise<Response>) {
  const request = vi.fn((url: string, init?: RequestInit) =>
    url === "/api/inbox"
      ? Response.json({ items: [], unread: 0, read_period_days: 30 })
      : handle(url, init),
  );
  vi.stubGlobal("fetch", request);
  const store = createStore();
  const fake = fakePlanSocket();
  store.set(serverInfoAtom, serverInfoSchema.parse(hostedFixture));
  store.set(roleFeatureAtom, "alpha");
  store.set(planSocketAtom, fake.socket);
  render(
    <Provider store={store}>
      <MemoryRouter initialEntries={["/changes"]}>
        <Feed />
        <ChangedSinceControl />
        <ChangesPage />
      </MemoryRouter>
    </Provider>,
  );
  return { request, store, fake };
}

function deferred() {
  let resolve!: (value: Response) => void;
  const promise = new Promise<Response>((done) => {
    resolve = done;
  });
  return { promise, resolve };
}

const comparison = (to: string) =>
  Response.json({
    feature: "alpha",
    before: "previous text",
    after: "updated text",
    to,
    passages: [],
    contributors: [],
  });

const failure = () =>
  Response.json({ error: "unavailable", message: "Server unavailable" }, { status: 503 });

function showDiff(file: string) {
  return screen.findByRole("button", { name: `Show diff for ${file}` });
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it.each([
  { file: path, from: "before", to: "after", recorded: "returned", label: "changed" },
  { file: added, from: "created", to: "created", recorded: "returned", label: "added" },
  { file: removed, from: "removed-at", to: "current", recorded: null, label: "removed" },
])(
  "test_mark_$label_document_only_after_showing_its_diff",
  async ({ file, from, to, recorded, label }) => {
    const held = deferred();
    let changed = rows;
    let shownOnWrite = false;
    const { request } = mount((url, init) => {
      if (url === "/api/seen?feature=alpha") return Response.json({ changed });
      if (url.startsWith("/api/history/compare?")) return held.promise;
      if (url === "/api/seen" && init?.method === "POST") {
        shownOnWrite = screen.queryByRole("group", { name: `Diff of ${file}` }) !== null;
        changed = changed.filter((row) => row.doc_path !== file);
        return Response.json({ ok: true });
      }
      throw new Error(`Unexpected request: ${url}`);
    });
    const button = await showDiff(file);
    expect(within(button.closest("li")!).getByText(label)).toBeTruthy();
    fireEvent.click(button);

    const query = new URLSearchParams({ path: file.slice(4), from, to });
    await waitFor(() =>
      expect(request).toHaveBeenCalledWith(
        `/api/history/compare?${query}`,
        expect.objectContaining({ method: "GET" }),
      ),
    );
    expect(request.mock.calls.some(([url]) => url === "/api/seen")).toBe(false);
    await act(async () => held.resolve(comparison(recorded ?? "current")));
    await screen.findByRole("button", { name: "What changed since you last looked · 2" });
    expect(shownOnWrite).toBe(true);
    expect(request).toHaveBeenCalledWith(
      "/api/seen",
      expect.objectContaining({
        method: "POST",
        body: JSON.stringify({ feature: "alpha", doc_path: file, version: recorded }),
      }),
    );
  },
);

it("test_retry_failed_list_and_seen_writes", async () => {
  let reads = 0;
  let writes = 0;
  let batches = 0;
  let changed = rows;
  const { request } = mount((url) => {
    if (url === "/api/seen?feature=alpha") {
      return ++reads === 1 ? failure() : Response.json({ changed });
    }
    if (url.startsWith("/api/history/compare?")) return comparison("after");
    if (url === "/api/seen") {
      if (++writes === 1) return failure();
      changed = changed.filter((row) => row.doc_path !== path);
      return Response.json({ ok: true });
    }
    if (url === "/api/seen/all?feature=alpha") {
      if (++batches === 1) return failure();
      changed = [];
      return Response.json({ ok: true });
    }
    throw new Error(`Unexpected request: ${url}`);
  });
  fireEvent.click(await screen.findByRole("button", { name: "Retry changes" }));
  fireEvent.click(await showDiff(path));
  const retry = await screen.findByRole("button", { name: "Retry marking seen" });
  expect(
    screen.getByRole("button", { name: "What changed since you last looked · 3" }),
  ).toBeTruthy();
  fireEvent.click(retry);
  await screen.findByRole("button", { name: "What changed since you last looked · 2" });

  const markAll = screen.getByRole("button", { name: "Mark all seen" });
  fireEvent.click(markAll);
  expect((await screen.findByRole("alert")).textContent).toContain("Could not mark all seen");
  expect(
    screen.getByRole("button", { name: "What changed since you last looked · 2" }),
  ).toBeTruthy();
  fireEvent.click(markAll);
  await screen.findByText("Nothing changed since you looked.");
  expect(request).toHaveBeenCalledWith(
    "/api/seen/all?feature=alpha",
    expect.objectContaining({
      method: "POST",
      body: "{}",
    }),
  );
});

it("test_refresh_after_push_resync_and_document_change_and_ignore_stale_lists", async () => {
  const reads: Array<ReturnType<typeof deferred>> = [];
  const { fake, store } = mount(() => {
    const read = deferred();
    reads.push(read);
    return read.promise;
  });
  const push = (feature: string) =>
    act(() => store.set(applyInboxMessageAtom, { type: "inbox", event: "changed", feature }));
  await waitFor(() => expect(reads).toHaveLength(1));
  push("beta");
  expect(reads).toHaveLength(1);
  push("alpha");
  expect(reads).toHaveLength(2);
  fake.resync();
  expect(reads).toHaveLength(3);
  fake.receive({ type: "doc_changed", path, hash: "new-hash" });
  expect(reads).toHaveLength(4);

  await act(async () => reads[3]!.resolve(Response.json({ changed: [rows[0]] })));
  await showDiff(path);
  await act(async () => reads[1]!.resolve(Response.json({ changed: rows })));
  expect(screen.queryByRole("button", { name: `Show diff for ${added}` })).toBeNull();

  act(() => store.set(activeFeatureAtom, "beta"));
  expect(reads).toHaveLength(5);
  await act(async () => reads[4]!.resolve(Response.json({ changed: [] })));
  await act(async () => reads[2]!.resolve(Response.json({ changed: rows })));
  await act(async () => reads[0]!.resolve(Response.json({ changed: rows })));
  expect(screen.getByText("Nothing changed since you looked.")).toBeTruthy();
  expect(screen.queryByRole("list", { name: "Changed documents" })).toBeNull();
});

it("test_retry_failed_diff_and_keep_feature_after_leaving_file", async () => {
  let comparisons = 0;
  let changed = rows;
  const { request, store } = mount((url) => {
    if (url === "/api/seen?feature=alpha") return Response.json({ changed });
    if (url.startsWith("/api/history/compare?")) {
      return ++comparisons === 1 ? failure() : comparison("after");
    }
    if (url === "/api/seen") {
      changed = changed.filter((row) => row.doc_path !== path);
      return Response.json({ ok: true });
    }
    throw new Error(`Unexpected request: ${url}`);
  });
  const button = await showDiff(path);
  // Leaving the file for /changes clears its role context.
  act(() => store.set(roleFeatureAtom, null));
  fireEvent.click(button);
  const retry = await screen.findByRole("button", { name: "Retry diff" });
  expect(request.mock.calls.some(([url]) => url === "/api/seen")).toBe(false);
  fireEvent.click(retry);
  await screen.findByRole("button", { name: "What changed since you last looked · 2" });
});
