import { render, screen, within } from "@testing-library/react";
import { Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { beforeAll, expect, it, vi } from "vitest";

import fixture from "@/plan/api/fixtures/chat-snapshot.json";
import hello from "@/plan/api/fixtures/hello.json";
import { checklistViewSchema } from "@/plan/api/schema";
import { chatSnapshotSchema, type SessionView } from "@/plan/api/schema-chat";
import { checklistAtom } from "@/plan/state/atoms";
import runFixture from "@/plan/api/fixtures/pressure-run.json";
import { pressureRunSchema } from "@/plan/api/schema-pressure";
import { snapshotAtom } from "./model";
import {
  installPanelLifecycle,
  media,
  mount,
  permissionSnapshot,
  storeFor,
} from "./panel-test-kit";
import { ChatPanel } from "./panel";
import { pressureRunAtom } from "./pressure/use-pressure";

// Cached before the tests run so a lazy boundary resolves on the next microtask.
beforeAll(async () => {
  await import("./room-content");
});

vi.mock("./transcript", () => ({ Transcript: () => <div role="log">Transcript</div> }));
vi.mock("./composer", () => ({ ComposerArea: () => <div>Composer</div> }));
vi.mock("./attention", () => ({ useAttention: vi.fn() }));
vi.mock("./start-chat", () => ({
  NewChatButton: () => <button>New chat</button>,
  StartingBrief: () => <div>Starting brief</div>,
}));
vi.mock("./end-chat", () => ({ useCanEndChat: () => false }));
vi.mock("./suggestion-cards", async (original) => ({
  ...(await original<typeof import("./suggestion-cards")>()),
  useSuggestionFeed: vi.fn(),
}));
vi.mock("@/plan/review/live", () => ({ useReviewLive: vi.fn() }));
vi.mock("./model", async (original) => ({
  ...(await original<typeof import("./model")>()),
  useChatSocket: vi.fn(),
}));

installPanelLifecycle();

it.each([true, false])(
  "the empty row holds the label and no offer (checklist primary: %s)",
  (primary) => {
    const store = storeFor();
    const checklist = checklistViewSchema.parse(hello.checklists[0]);
    const title = "Pressure-test adopt-ecc-…";
    store.set(checklistAtom, {
      ...checklist,
      primary: primary ? { ...checklist.primary!, label: title } : null,
    });
    const { container } = mount(store);
    const line = container.querySelector<HTMLElement>(".chat-state-line")!;
    // With no chat the line draws no visible words, only the polite region's "No chat".
    expect(line.querySelector(".chat-state-row")).toBeNull();
    expect(within(line).getByRole("status").textContent).toBe("No chat");
    expect(within(container).queryByText(title)).toBeNull();
    const head = container.querySelector("header")!;
    const heading = within(head).getByRole("heading", { name: "New chat" });
    expect(heading.hasAttribute("data-new")).toBe(true);
  },
);

it("a pressure run's panel is the chat head, one feed and the composer: no run block at the top", () => {
  const store = storeFor();
  const snapshot = chatSnapshotSchema.parse(fixture);
  const run = pressureRunSchema.parse(runFixture);
  const session = {
    ...snapshot.session!,
    id: "session-1",
    kind: "pressure" as const,
    state: "idle" as const,
  };
  store.set(snapshotAtom, { ...snapshot, session, turns: [] });
  store.set(pressureRunAtom, run);
  // The rail's files are links, so this panel is drawn inside a router.
  const { container } = render(
    <Provider store={store}>
      <MemoryRouter>
        <ChatPanel />
      </MemoryRouter>
    </Provider>,
  );

  const top = container.querySelector<HTMLElement>(".chat-panel-top")!;
  expect(within(top).getByRole("heading", { name: "Pressure test" })).toBeTruthy();
  expect(top.querySelector(".chat-head-sub")?.textContent).toContain("Round 2 of 2");
  expect(within(top).getByRole("button", { name: "Stop" })).toBeTruthy();
  expect(top.querySelector("[data-pressure-timeline]")).toBeNull();
  // The feed stands in the transcript's place, the composer after it.
  const feed = screen.getByRole("region", { name: "Pressure test run" });
  expect(screen.queryByRole("log")).toBeNull();
  expect(top.compareDocumentPosition(feed) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  expect(
    feed.compareDocumentPosition(screen.getByText("Composer")) & Node.DOCUMENT_POSITION_FOLLOWING,
  ).toBeTruthy();
});

it("an authoring chat keeps the transcript while a pressure run goes on elsewhere", () => {
  const store = storeFor();
  const snapshot = chatSnapshotSchema.parse(fixture);
  store.set(snapshotAtom, { ...snapshot, session: { ...snapshot.session!, kind: "authoring" } });
  store.set(pressureRunAtom, pressureRunSchema.parse(runFixture));
  mount(store);

  expect(screen.getByRole("log")).toBeTruthy();
  expect(screen.queryByRole("region", { name: "Pressure test run" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Stop" })).toBeNull();
});

const subLines: Array<[SessionView["state"], string | null]> = [
  ["starting", "Starting"],
  ["working", "Working"],
  ["idle", null],
  ["ending", "Wrapping up"],
  ["ended", "Ended"],
  ["failed", "Stopped"],
];

it.each(subLines)("the head's sub-line for %s shows %s", (state, words) => {
  const store = storeFor();
  const snapshot = chatSnapshotSchema.parse(fixture);
  store.set(snapshotAtom, {
    ...snapshot,
    session: { ...snapshot.session!, kind: "authoring", state, failure: null },
    previous: null,
  });
  const { container } = mount(store);
  const sub = container.querySelector<HTMLElement>("header .chat-head-sub .chat-state-row");
  expect(sub?.textContent ?? null).toBe(words);
});

it("the head's sub-line shows Needs your answer for a permission state", () => {
  const store = storeFor();
  store.set(snapshotAtom, permissionSnapshot());
  const { container } = mount(store);
  const row = container.querySelector<HTMLElement>("header .chat-head-sub .chat-state-row")!;
  expect(row.textContent).toContain("Needs your answer");
  expect(row.querySelector("[aria-hidden=true]")?.textContent).toBe("⚠");
  expect(container.querySelectorAll(".aurora-roundel")).toHaveLength(0);
});

it("the sheet button's permission glyph keeps its role and accessible name", () => {
  media(false);
  const store = storeFor();
  store.set(snapshotAtom, permissionSnapshot());
  mount(store);
  const button = screen.getByRole("button", { name: "Open chat, 1 decision waiting" });
  const glyph = within(button).getByRole("img", { name: "Needs a decision" });
  expect(glyph.querySelector('[data-kind="permission"]')).toBeTruthy();
});

it.each([
  ["starting", "Starting session", "starting"],
  ["working", "Working", "drafting"],
  ["ending", "Writing final notes", "drafting"],
] as const)("the sheet button's %s glyph keeps its status text", (state, label, kind) => {
  media(false);
  const store = storeFor();
  const snapshot = chatSnapshotSchema.parse(fixture);
  store.set(snapshotAtom, {
    ...snapshot,
    session: { ...snapshot.session!, state },
    turns: [],
  });
  mount(store);
  const button = screen.getByRole("button", { name: `Open chat, ${label}` });
  expect(within(button).getByRole("status").textContent).toBe(label);
  expect(button.querySelector(`.activity-glyph[data-kind="${kind}"]`)).toBeTruthy();
});
