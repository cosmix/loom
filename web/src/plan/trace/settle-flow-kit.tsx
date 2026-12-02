import { act, cleanup, render } from "@testing-library/react";
import { createStore } from "jotai";
import { Provider, useAtomValue } from "jotai/react";
import type { ReactNode } from "react";
import { MemoryRouter } from "react-router";
import { afterEach, beforeEach, vi } from "vitest";

import { initClient } from "@/plan/api/client";
import authoringFixture from "@/plan/api/fixtures/authoring.json";
import docFixture from "@/plan/api/fixtures/files-doc.json";
import serverInfoFixture from "@/plan/api/fixtures/server-info.json";
import traceFixture from "@/plan/api/fixtures/trace.json";
import { authoringViewSchema, serverInfoSchema } from "@/plan/api/schema";
import { traceViewSchema, type TraceView } from "@/plan/api/schema-trace";
import { docChangedAtom } from "@/plan/files/atoms";
import { authoringAtom, planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { COMMIT, JOB, deliver, kit } from "./components-kit";
import { SettleControl } from "./settle-control";
import { traceAtom } from "./state";

export const S02 = "doc/product/demo/section_02.md";
export const S03 = "doc/product/demo/section_03.md";
export const HASH = "sha256:5e771ed0c0ffee";
export const STALE_MESSAGE =
  "the planning view is catching up with the document; try again in a moment";
export const UNRESOLVED = {
  error: "unresolved",
  message: "unresolved points",
  my_calls: 2,
  open_questions: 1,
};

type Answer = { status: number; body: unknown };

/** The state each test reads and sets; `registerSettleHarness` resets it before every test. */
export const flow = {} as {
  posts: URLSearchParams[];
  trace: TraceView;
  settleAnswers: Answer[];
  /** When set, the next settle request waits for `release()` before it answers. */
  hold: { release: () => void } | null;
  /** When false a saved answer leaves the served trace as it was, as a trace that trails the write. */
  writes: boolean;
  store: ReturnType<typeof createStore>;
};

function json(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json" },
  });
}

function settleResponse(): Promise<Response> {
  const next = flow.settleAnswers.shift() ?? { status: 200, body: savedBody() };
  if (next.status === 200 && flow.writes) {
    const doc = flow.trace.documents.find((entry) => entry.path === S03);
    if (doc) doc.settle = "settled";
  }
  if (!flow.hold) return Promise.resolve(json(next.body, next.status));
  return new Promise((resolve) => {
    flow.hold = { release: () => resolve(json(next.body, next.status)) };
  });
}

function savedBody() {
  return {
    result: "saved",
    hash: "sha256:after",
    validation: null,
    commit: { state: "pending", job: "3f9a1c2e-1" },
  };
}

/** Registers the per-test setup and teardown; call once at the top of a test file. */
export function registerSettleHarness() {
  beforeEach(() => {
    flow.posts = [];
    flow.settleAnswers = [];
    flow.hold = null;
    flow.writes = true;
    kit.fake = fakePlanSocket({ sendResult: false });
    flow.trace = traceViewSchema.parse(structuredClone(traceFixture));
    const draft = flow.trace.documents.find((entry) => entry.path === S03);
    // Settled here as a written draft; the fixture lists it unwritten, which nothing settles.
    if (draft) Object.assign(draft, { settle: "draft", progress: "written", settleable: true });
    vi.stubGlobal("fetch", (input: RequestInfo | URL, init?: RequestInit) => {
      const raw = typeof input === "string" ? input : input instanceof URL ? input.href : input.url;
      const url = new URL(raw, "http://localhost");
      if (url.pathname === "/api/trace/demo") {
        return Promise.resolve(json(structuredClone(flow.trace)));
      }
      if (url.pathname === "/api/settle" && init?.method === "POST") {
        flow.posts.push(url.searchParams);
        return settleResponse();
      }
      if (url.pathname === "/api/doc") {
        return Promise.resolve(
          json({ ...docFixture, path: url.searchParams.get("path"), hash: HASH }),
        );
      }
      return Promise.resolve(json({ error: "not_found", message: "no such route" }, 404));
    });
  });

  afterEach(() => {
    cleanup();
    vi.unstubAllGlobals();
  });
}

export function mount(ui: ReactNode) {
  flow.store = createStore();
  initClient(flow.store);
  flow.store.set(serverInfoAtom, serverInfoSchema.parse({ ...serverInfoFixture, read_only: [] }));
  flow.store.set(authoringAtom, authoringViewSchema.parse({ ...authoringFixture, holder: null }));
  flow.store.set(planSocketAtom, kit.fake.socket);
  flow.store.set(traceAtom("demo"), { trace: flow.trace, error: null });
  return render(ui, {
    wrapper: ({ children }) => (
      <Provider store={flow.store}>
        <MemoryRouter>{children}</MemoryRouter>
      </Provider>
    ),
  });
}

/** The control with the opened document's hash, which moves when a write reloads it (as the
 *  source and summary pages' does). */
function Followed({ path }: { path: string }) {
  const moved = useAtomValue(docChangedAtom)[path];
  return <SettleControl feature="demo" path={path} hash={moved ?? HASH} />;
}

export const settle = (path: string) => <Followed path={path} />;

/** The end of the saved answer's commit on section 03: made, or `unchanged` (nothing to commit). */
export function commitEnds(state: "committed" | "unchanged" = "committed") {
  const commit = state === "committed" ? COMMIT : null;
  deliver({ type: "settle_commit", job: JOB, path: S03, state, commit, reason: null });
}

/** The trace as the watcher would later publish it: S03 settled. */
export function publishSettled() {
  const later = structuredClone(flow.trace);
  const doc = later.documents.find((entry) => entry.path === S03);
  if (doc) doc.settle = "settled";
  act(() => flow.store.set(traceAtom("demo"), { trace: later, error: null }));
}
