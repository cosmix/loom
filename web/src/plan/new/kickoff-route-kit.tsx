import { cleanup, render } from "@testing-library/react";
import { Provider } from "jotai";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, vi } from "vitest";

import snapshotFixture from "@/plan/api/fixtures/chat-snapshot.json";
import checklistFixture from "@/plan/api/fixtures/checklist.json";
import treeFixture from "@/plan/api/fixtures/files-tree.json";
import { checklistViewSchema, type ChecklistView } from "@/plan/api/schema";
import { sessionViewSchema, type SessionView } from "@/plan/api/schema-chat";
import type { KickoffView } from "@/plan/api/schema-kickoff";
import { snapshotAtom } from "@/plan/chat/model";
import { ScreenSync } from "@/plan/chat/screen-sync";
import { storeFor } from "@/plan/chat/panel-test-kit";
import { resetKickoffLanding } from "@/plan/new/kickoff-landing";
import { KickoffRoute } from "@/plan/new/kickoff-route";
import { kickoffSessionAtom } from "@/plan/new/kickoff-state";
import { kickoffAtom, planSocketAtom, projectAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

export const session = sessionViewSchema.parse({ ...snapshotFixture.session, state: "idle" });
export const LIVE = `?session=${session.id}`;

/** A feature whose vision the landing hook waits for; no metaplan, so no follow-up. */
export const feature: ChecklistView = {
  feature: "planner-search",
  pitch: null,
  has_product: true,
  sections: [],
  plans: { listed: 0, total: 0, written: 0, running: 0, done: 0 },
  untested: 0,
  metaplans: [],
  plan_rows: [],
  current: { kind: "step", number: 1 },
  steps: [],
  primary: null,
  secondary: [],
  items: [],
};

/** A built feature with a metaplan: what a follow-up can be for. */
export const atlas: ChecklistView = checklistViewSchema.parse({
  ...checklistFixture.checklists[0]!,
  feature: "atlas",
  metaplans: [{ path: "doc/plans/atlas/index.md", title: "Atlas roadmap" }],
  plan_rows: [
    {
      slug: "atlas-01",
      path: "doc/plans/atlas/archive/DONE-PLAN-atlas-01.md",
      title: "Plan atlas-01",
      state: "done",
      pressure_date: null,
      listed: true,
    },
  ],
  plans: { listed: 1, total: 1, written: 1, running: 0, done: 1 },
  current: { kind: "ready_all_done" },
  primary: null,
  secondary: [],
  items: [],
  candidates: [],
});

export const kickoff: KickoffView = {
  session: session.id,
  target: null,
  shape: {
    size: "feature",
    name: "planner-search",
    proposal: true,
    problem: "Finding plans takes too long.",
    decisions: [],
    questions: [],
    sections: [],
  },
};

export function chatSocket() {
  const fake = fakePlanSocket();
  const receive = (frame: object) => fake.receive({ type: "chat", ...frame });
  const result = (error: string | null = null) => {
    const sent = fake.sent.at(-1);
    if (sent?.type !== "chat") throw new Error("Expected a chat command");
    receive({ frame: "result", client_id: sent.client_id, ok: error === null, error });
  };
  const accept = (chat: string) => {
    const sent = fake.sent.at(-1);
    if (sent?.type !== "chat" || sent.command !== "post") throw new Error("Expected a room post");
    const { client_id } = sent;
    receive({ frame: "room", room: "accepted", chat, client_id, id: "message-1" });
  };
  return { socket: fake.socket, send: fake.send, receive, result, accept };
}

export function mount({
  current = null,
  view = null,
  tab = null,
  state = null,
  search = "",
  checklists = [],
  screenSync = false,
}: {
  current?: SessionView | null;
  view?: KickoffView | null;
  tab?: string | null;
  state?: Record<string, unknown> | null;
  search?: string;
  checklists?: ChecklistView[];
  /** Mount the app's `ScreenSync` beside the route, so the screen's chat follows the route. */
  screenSync?: boolean;
} = {}) {
  const store = storeFor();
  const socket = chatSocket();
  store.set(planSocketAtom, socket.socket);
  store.set(snapshotAtom, { session: current, turns: [], queue: [] });
  store.set(kickoffAtom, view);
  store.set(kickoffSessionAtom, tab);
  store.set(projectAtom, { checklists, standalone: [], moves: [] });
  const element = screenSync ? (
    <>
      <ScreenSync />
      <KickoffRoute />
    </>
  ) : (
    <KickoffRoute />
  );
  const router = createMemoryRouter([{ path: "*", element }], {
    initialEntries: [{ pathname: "/new", search, state }],
  });
  const navigate = vi.spyOn(router, "navigate");
  const rendered = render(
    <Provider store={store}>
      <RouterProvider router={router} />
    </Provider>,
  );
  return { ...rendered, store, socket, router, navigate };
}

/** The per-test reset: a fetch that serves the tree and refuses drafts, a desktop-wide viewport. */
export function installKickoffRouteLifecycle() {
  beforeEach(() => {
    localStorage.clear();
    resetKickoffLanding();
    vi.stubGlobal(
      "fetch",
      vi.fn<typeof fetch>().mockImplementation((input) => {
        const draft = String(input).startsWith("/api/kickoffs/");
        const body = draft ? { error: "not_found" } : treeFixture;
        return Promise.resolve(new Response(JSON.stringify(body), { status: draft ? 404 : 200 }));
      }),
    );
    vi.spyOn(window, "matchMedia").mockImplementation((query) => ({
      matches: query.includes("min-width"),
      media: query,
      onchange: null,
      addEventListener() {},
      removeEventListener() {},
      addListener() {},
      removeListener() {},
      dispatchEvent: () => false,
    }));
  });
  afterEach(() => {
    cleanup();
    localStorage.clear();
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
  });
}
