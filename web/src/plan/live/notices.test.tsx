import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Provider } from "jotai/react";
import { atom, createStore } from "jotai/vanilla";
import { MemoryRouter } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import docFixture from "@/plan/api/fixtures/files-doc.json";
import { docViewSchema } from "@/plan/api/schema-files";
import { docRel, toAddress } from "@/plan/files/address";
import { planSocketAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { LiveNotices, resolveRange } from "./notices";
import type { OfflineRecovery } from "./offline-return";
import { openLiveDoc } from "./provider";
import { createLiveWriting } from "./status";

const doc = { ...docViewSchema.parse(docFixture), feature: "sample & example" };
const path = docRel(doc.path);
const close: (() => void)[] = [];

afterEach(() => {
  cleanup();
  for (const fn of close.splice(0)) fn();
  vi.useRealTimers();
});

function setup(feature: string | null = doc.feature) {
  const store = createStore();
  const socket = fakePlanSocket();
  store.set(planSocketAtom, socket.socket);
  const handle = openLiveDoc(store, path);
  const writing = handle.writing!;
  close.push(() => handle.close());
  handle.ytext.insert(0, "😀 Before\nchanged passage");
  writing.synced();
  const onJump = vi.fn();
  render(
    <Provider store={store}>
      <MemoryRouter>
        <LiveNotices doc={{ ...doc, feature }} handle={handle} onJump={onJump} />
      </MemoryRouter>
    </Provider>,
  );
  return { handle, onJump, socket, store, writing };
}

it("anchors UTF-16 passages through later edits and dismisses them", () => {
  const { handle, onJump, socket, writing } = setup();
  socket.receive({
    type: "live_writing",
    event: "notice",
    path,
    notice: { kind: "claude_changed", turn: "turn 1" },
    range: { start: 10, end: 17 },
  });
  expect(screen.getByText("Claude changed this passage while you were editing")).toBeTruthy();
  const comparison = new URL(
    screen.getByRole("link", { name: "Compare" }).getAttribute("href")!,
    location.href,
  );
  expect(comparison.pathname).toBe(toAddress(doc.path));
  expect(Object.fromEntries(comparison.searchParams)).toEqual({ diff: "turn", turn: "turn 1" });
  act(() => handle.ytext.insert(0, "New line\n"));
  const range = resolveRange(handle.ydoc, writing.ranges()[0].anchor);
  expect(range).toEqual({ start: 19, end: 26 });
  fireEvent.click(screen.getByRole("button", { name: "Go to passage" }));
  expect(onJump).toHaveBeenCalledWith(3);
  fireEvent.click(screen.getByRole("button", { name: /dismiss notice/i }));
  expect(writing.ranges()).toEqual([]);
});

function compareTarget() {
  const href = screen.getByRole("link", { name: "Compare" }).getAttribute("href")!;
  const url = new URL(href, location.href);
  return { pathname: url.pathname, query: Object.fromEntries(url.searchParams) };
}

it("labels a repository change and compares against the version before the merge", () => {
  const { socket } = setup();
  socket.receive({
    type: "live_writing",
    event: "notice",
    path,
    notice: { kind: "repository_changed", merged_at_ms: 1_760_000_000_456 },
    range: { start: 10, end: 17 },
  });
  expect(
    screen.getByText("The repository changed this passage while you were editing"),
  ).toBeTruthy();
  expect(screen.queryByText(/while you were offline/)).toBeNull();
  expect(compareTarget()).toEqual({
    pathname: toAddress(doc.path),
    query: { diff: "head", from: "before_merge:1760000000456", to: "current" },
  });
});

it("keeps a removed document on the old path and links to the moved file", () => {
  const { handle, socket, store, writing } = setup(null);
  socket.receive({
    type: "live_writing",
    event: "notice",
    path,
    notice: { kind: "removed", moved_to: "product/demo/moved.md" },
  });
  expect(handle.path).toBe(path);
  expect(store.get(writing.removed)).toBe(true);
  expect(screen.getByText("This file was removed outside the editor")).toBeTruthy();
  expect(screen.getByRole("link", { name: "Open moved file" }).getAttribute("href")).toBe(
    "/files/product/demo/moved.md",
  );
  expect(screen.getByRole("button", { name: "Copy text" })).toBeTruthy();
  expect(screen.queryByRole("link", { name: "Compare" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: /dismiss notice/i }));
  expect(store.get(writing.removed)).toBe(true);
  expect(screen.getByRole("button", { name: "Copy text" })).toBeTruthy();
});

it("expires only the flash after three seconds", () => {
  vi.useFakeTimers();
  const { socket, writing } = setup();
  const range = { start: 10, end: 17 };
  socket.receive({
    type: "live_writing",
    event: "notice",
    path,
    range,
    notice: { kind: "others_changed", merged_at_ms: 1_760_000_000_123 },
  });
  socket.receive({ type: "live_writing", event: "flash", path, range, ms: 3000 });
  expect(writing.ranges().map((entry) => entry.flash)).toEqual([false, true]);
  vi.advanceTimersByTime(2999);
  expect(writing.ranges()).toHaveLength(2);
  vi.advanceTimersByTime(1);
  expect(writing.ranges().map((entry) => entry.flash)).toEqual([false]);
});

it("shows recovery errors before sync and anchors successful overlaps after sync", () => {
  const { handle, store } = setup();
  const offline: OfflineRecovery = {
    result: atom(null) as OfflineRecovery["result"],
    persistent: atom(true),
    takeOverlaps: vi
      .fn()
      .mockReturnValueOnce([{ start: 10, end: 17, merged_at_ms: 1_760_000_000_123 }])
      .mockReturnValue([]),
    mayHaveDraft: () => true,
    async recover() {
      return false;
    },
  };
  const writing = createLiveWriting(store, handle.ytext, offline);
  close.push(writing.close);
  const replacement = { ...handle, writing, offline };
  render(
    <Provider store={store}>
      <MemoryRouter>
        <LiveNotices doc={doc} handle={replacement} onJump={vi.fn()} />
      </MemoryRouter>
    </Provider>,
  );
  act(() =>
    store.set(offline.result, {
      ok: false,
      status: 409,
      error: "conflict",
      message: "File moved",
      draftText: "my retained edit",
    }),
  );
  expect(screen.getByText("File moved")).toBeTruthy();
  fireEvent.click(screen.getByText("Show draft to copy"));
  const retained = screen.getByRole("textbox", { name: "Retained draft" }) as HTMLTextAreaElement;
  expect(retained.readOnly).toBe(true);
  expect(retained.value).toBe("my retained edit");
  act(() =>
    store.set(offline.result, {
      ok: true,
      value: { overlaps: [{ start: 10, end: 17, merged_at_ms: 1_760_000_000_123 }] },
    }),
  );
  expect(writing.ranges()).toEqual([]);
  act(() => writing.synced());
  expect(screen.getByText("Others changed this passage while you were offline")).toBeTruthy();
  expect(compareTarget()).toEqual({
    pathname: toAddress(doc.path),
    query: { diff: "head", from: "before_merge:1760000000123", to: "current" },
  });
  expect(writing.ranges()).toHaveLength(1);
  writing.synced();
  expect(writing.ranges()).toHaveLength(1);
});
