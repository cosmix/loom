import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { createStore } from "jotai";
import { Provider } from "jotai/react";
import { MemoryRouter, Route, Routes } from "react-router";
import { expect, vi } from "vitest";

import { initClient } from "@/plan/api/client";
import authoringFixture from "@/plan/api/fixtures/authoring.json";
import checklistFixture from "@/plan/api/fixtures/checklist.json";
import helloFixture from "@/plan/api/fixtures/hello.json";
import serverInfoFixture from "@/plan/api/fixtures/server-info.json";
import summaryPanelFixture from "@/plan/api/fixtures/summary-panel.json";
import { authoringViewSchema, serverInfoSchema, type ServerInfo } from "@/plan/api/schema";
import { connectPlanSocket } from "@/plan/api/socket";
import { demoChecklist } from "@/plan/header/shell-contracts-kit";
import { PlanShell } from "@/plan/shell";
import {
  authoringAtom,
  checklistAtom,
  planSocketAtom,
  serverInfoAtom,
  youAtom,
} from "@/plan/state/atoms";
import { FakeWebSocket } from "@/test/fake-web-socket";

export { desktopMedia, renderAt } from "@/plan/header/shell-contracts-kit";

export type Store = ReturnType<typeof createStore>;

/** The one read-only entry a hosted planner carries: Claude is unavailable, saves continue. */
export const CLAUDE_UNAVAILABLE_MESSAGE =
  "Claude is not available on this planner. Contact your administrator.";
export const CLAUDE_UNAVAILABLE = {
  what: "claude",
  message: CLAUDE_UNAVAILABLE_MESSAGE,
  fix: "",
} as const;

export const PLAIN_HTTP_BANNER = /This server is plain HTTP/;

const HOSTED_YOU = {
  public_id: "0123456789abcdef",
  name: "Grace",
  person: { id: "person-1", display_name: "Grace Hopper", email: "grace@example.test" },
};

/*
 * ServerInfo values are built as plain objects and cast: the hosted fields are what the feature
 * adds, so a typed builder would not compile before it exists, and the contracts must fail on
 * behaviour, not on the build.
 */

/** The solo fixture with `patch` laid over it. */
export function soloInfo(patch: Record<string, unknown> = {}): ServerInfo {
  return { ...serverInfoSchema.parse(serverInfoFixture), ...patch } as unknown as ServerInfo;
}

/** A hosted planner behind a sign-in provider; its read-only list is the Claude entry. */
export function hostedInfo(patch: Record<string, unknown> = {}): ServerInfo {
  const {
    hosted = {
      open: false,
      sign_out_url: "https://login.example.test/sign-out",
      may_create: true,
      needs_nickname: false,
    },
    ...server
  } = patch;
  return {
    project: "example",
    project_key: "example-1234",
    port: 7272,
    remote: false,
    read_only: [CLAUDE_UNAVAILABLE],
    stopping: false,
    summaries_auto: true,
    hosted:
      typeof hosted === "object" && hosted !== null
        ? { email_identifies: true, ...hosted }
        : hosted,
    you: HOSTED_YOU,
    ...server,
  } as unknown as ServerInfo;
}

export function storeWithServer(info: ServerInfo): Store {
  const store = createStore();
  store.set(serverInfoAtom, info);
  return store;
}

/** A solo store whose browser is the authoring holder: `you` is the fixture's holder. */
export function holderStore(info: ServerInfo): Store {
  const store = storeWithServer(info);
  store.set(youAtom, info.you);
  store.set(authoringAtom, authoringViewSchema.parse(authoringFixture));
  return store;
}

/** A store holding the demo checklist, for the header on a feature route. */
export function headerStore(info: ServerInfo): Store {
  const store = storeWithServer(info);
  store.set(checklistAtom, demoChecklist());
  return store;
}

/** Visible text of a container with whitespace runs collapsed. */
export function textOf(node: Node): string {
  return (node.textContent ?? "").replace(/\s+/g, " ").trim();
}

export function expectNoShareControl(): void {
  for (const role of ["button", "menuitem", "link"] as const) {
    expect(screen.queryAllByRole(role, { name: /share/i }), `${role} named Share`).toHaveLength(0);
  }
}

export type Recorded = { path: string; method: string; body: string | undefined };

function jsonResponse(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json" },
  });
}

function pathOf(input: RequestInfo | URL): string {
  const raw = typeof input === "string" ? input : input instanceof URL ? input.href : input.url;
  return new URL(raw, "http://localhost").pathname;
}

/**
 * Stubs `fetch` for a mounted shell and records every call. `/api/server` answers with `server`
 * when given; the summaries routes answer 200 with the panel fixture (the real POST answers the
 * panel too); everything else is a 404 the shell ignores.
 */
export function stubPlannerFetch(server?: ServerInfo): Recorded[] {
  const calls: Recorded[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      const path = pathOf(input);
      const body = typeof init?.body === "string" ? init.body : undefined;
      calls.push({ path, method: init?.method ?? "GET", body });
      if (path === "/api/server" && server) return jsonResponse(server);
      if (path.startsWith("/api/summaries/")) return jsonResponse(summaryPanelFixture);
      return jsonResponse({ error: "not_found" }, 404);
    }),
  );
  return calls;
}

/** The shell around a stub page: "/" shows a home page, "/f/:feature" a page naming the feature. */
export function renderShell(store: Store, path: string) {
  initClient(store);
  return render(
    <Provider store={store}>
      <MemoryRouter initialEntries={[path]}>
        <Routes>
          <Route path="/" element={<PlanShell />}>
            <Route index element={<p>home page</p>} />
            <Route path="f/:feature" element={<p>page of feature alpha</p>} />
          </Route>
        </Routes>
      </MemoryRouter>
    </Provider>,
  );
}

const handles: Array<{ dispose: () => void }> = [];

/** Disposes every socket `connectFakeSocket` opened; call from afterEach. */
export function disposeSockets(): void {
  for (const handle of handles.splice(0)) handle.dispose();
}

/**
 * Connects the planner socket over `FakeWebSocket` and waits for the probe to let it open. The
 * probe parses `/api/server`, so a ServerInfo the schema rejects never reaches the socket.
 */
export async function connectFakeSocket(store: Store): Promise<FakeWebSocket> {
  FakeWebSocket.reset();
  const handle = connectPlanSocket(store, {
    WebSocketImpl: FakeWebSocket as unknown as typeof WebSocket,
  });
  act(() => store.set(planSocketAtom, handle));
  handles.push(handle);
  await vi.waitFor(() => {
    if (FakeWebSocket.last === undefined) {
      throw new Error("no socket opened: the hosted GET /api/server answer was not accepted");
    }
  });
  return FakeWebSocket.last!;
}

/** A hello frame for a hosted planner whose only feature is "alpha". */
export function hostedHello(info: ServerInfo) {
  return {
    ...helloFixture,
    you: HOSTED_YOU,
    server: info,
    checklists: [{ ...checklistFixture.checklists[0]!, feature: "alpha" }],
    standalone: [],
    moves: [],
  };
}

/** The automatic-rebuild switch in the open Settings dialog's Summaries pane. */
export function autoRebuildSwitch(): HTMLInputElement {
  const dialog = screen.getByRole("dialog", { name: "Settings" });
  return within(dialog).getByRole("switch", {
    name: "Rebuild summaries automatically",
  }) as HTMLInputElement;
}

/** Opens Settings from the header, chooses the Summaries pane and returns the switch. */
export function openAutoRebuildSwitch(): HTMLInputElement {
  fireEvent.click(screen.getByRole("button", { name: "Settings" }));
  fireEvent.click(screen.getByRole("tab", { name: "Summaries" }));
  return autoRebuildSwitch();
}

export function autoPosts(calls: Recorded[]): Recorded[] {
  return calls.filter((call) => call.path === "/api/summaries/auto");
}
