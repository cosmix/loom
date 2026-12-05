import { act, cleanup, render, screen } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import type { ReactNode } from "react";
import { afterEach, beforeEach, expect, it } from "vitest";

import { TooltipProvider } from "@/components/ui/tooltip";
import fixture from "@/plan/api/fixtures/chat-snapshot.json";
import { chatSnapshotSchema, type Item } from "@/plan/api/schema-chat";
import { useAttention } from "@/plan/chat/attention";
import { snapshotAtom } from "@/plan/chat/model";
import { InboxControl } from "@/plan/inbox/inbox-control";
import { inboxSummaryAtom } from "@/plan/inbox/state";

const snapshot = chatSnapshotSchema.parse(fixture);

const pending: Item = {
  type: "permission",
  id: "request-1",
  request_id: "request-1",
  tool: "Bash",
  input: "ls doc/",
  status: "pending",
  deny_reason: null,
  note: null,
  expires_at: "2026-12-05T10:00:00Z",
  fetch: null,
};

type Store = ReturnType<typeof createStore>;

function AttentionHost(): null {
  useAttention();
  return null;
}

function setUnread(store: Store, unread: number): void {
  act(() => store.set(inboxSummaryAtom, { unread, waiting: [], per_feature: [] }));
}

function setAttention(store: Store, items: Item[]): void {
  act(() =>
    store.set(snapshotAtom, { ...snapshot, turns: [{ ...snapshot.turns[0], open: true, items }] }),
  );
}

/** Mounts the control beside the tab-title hook; the returned function unmounts the hook. */
function mount(store: Store): () => void {
  const tree = (withAttention: boolean): ReactNode => (
    <Provider store={store}>
      <TooltipProvider>
        <InboxControl />
        {withAttention ? <AttentionHost /> : null}
      </TooltipProvider>
    </Provider>
  );
  const mounted = render(tree(true));
  return () => act(() => mounted.rerender(tree(false)));
}

function control(): HTMLElement {
  return screen.getByRole("button", { name: /^Inbox/ });
}

function occurrences(text: string, part: string): number {
  return text.split(part).length - 1;
}

function politeText(): string {
  const regions = document.querySelectorAll('[aria-live="polite"], [role="status"]');
  return [...regions].map((region) => region.textContent ?? "").join(" ");
}

beforeEach(() => {
  document.title = "Project · loom";
});

afterEach(() => {
  cleanup();
});

function expectCount(unread: number): void {
  if (unread > 0) {
    expect(screen.getByRole("button", { name: `Inbox, ${unread} unread` })).toBe(control());
    expect(control().textContent).toContain(String(unread));
    expect(document.title.startsWith(`(${unread}) `)).toBe(true);
  } else {
    expect(screen.getByRole("button", { name: "Inbox" })).toBe(control());
    expect(control().textContent ?? "").not.toMatch(/\d/);
    expect(document.title.startsWith("(")).toBe(false);
  }
}

it("inbox control names its unread count and puts it in the tab title", () => {
  const store = createStore();
  setAttention(store, []);
  setUnread(store, 3);
  const dropAttention = mount(store);
  expectCount(3);

  setUnread(store, 0);
  expectCount(0);
  setUnread(store, 3);
  expectCount(3);

  setUnread(store, 4);
  expectCount(4);
  expect(politeText()).toContain("4");

  setAttention(store, [pending]);
  expect(occurrences(document.title, "(4) ")).toBe(1);
  expect(occurrences(document.title, "(!) ")).toBe(1);

  dropAttention();
  expect(document.title).not.toContain("(4) ");
  expect(document.title).not.toContain("(!) ");
});
