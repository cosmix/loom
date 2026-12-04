import { createStore } from "jotai/vanilla";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { apiGet, initClient } from "@/plan/api/client";
import helloJson from "@/plan/api/fixtures/hello.json";
import hostedServer from "@/plan/api/fixtures/server-info-hosted.json";
import signedOutJson from "@/plan/api/fixtures/signed-out.json";
import {
  planMessageSchema,
  serverInfoSchema,
  youSchema,
  type ProjectChecklistView,
} from "@/plan/api/schema";
import { connectPlanSocket } from "@/plan/api/socket";
import { featureRolesAtom, roleAtom, roleFeatureAtom } from "@/plan/members/role-atoms";
import {
  activeFeatureAtom,
  authorBlockReasonAtom,
  authoringAtom,
  canAuthorAtom,
  checklistAtom,
  connectionAtom,
  connectionPhaseAtom,
  draftTeamAtom,
  featuresAtom,
  isHolderAtom,
  kickoffAtom,
  movesAtom,
  projectAtom,
  serverInfoAtom,
  signedOutAtom,
  standaloneAtom,
  stoppingAtom,
  unauthorizedAtom,
  youAtom,
} from "@/plan/state/atoms";
import { FakeWebSocket } from "@/test/fake-web-socket";

const message = planMessageSchema.parse(helloJson);
if (message.type !== "hello") throw new Error("hello.json is not a hello frame");
const hello = message;
const demo = { ...hello.checklists[0], feature: "demo" };
const other = { ...demo, feature: "other" };
const project: ProjectChecklistView = {
  checklists: [demo, other],
  standalone: [
    {
      slug: "standalone",
      path: "doc/plans/PLAN-standalone.md",
      state: "written",
      title: "Standalone",
      last_change: null,
      pressure_date: null,
      has_summary: false,
    },
  ],
  moves: [{ id: "move", kind: "move_into_feature", label: "Move plan", target: null }],
};

it("derives the phase from connection state", () => {
  const store = createStore();
  expect(store.get(connectionPhaseAtom)).toBe("connecting");
  store.set(connectionAtom, (current) => ({ ...current, phase: "open", everOpen: true }));
  expect(store.get(connectionPhaseAtom)).toBe("open");
});

describe("sign-out state", () => {
  const deps = { WebSocketImpl: FakeWebSocket as unknown as typeof WebSocket };
  let connection: ReturnType<typeof connectPlanSocket> | undefined;

  beforeEach(() => {
    vi.useFakeTimers();
    FakeWebSocket.reset();
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => new Response(JSON.stringify(hostedServer))),
    );
  });

  afterEach(() => {
    connection?.dispose();
    connection = undefined;
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it.each([
    ["not_signed_in", "signed_out"],
    ["unauthorized", "unauthorized"],
  ] as const)("sets the terminal state for an API refusal with %s", async (error, phase) => {
    const store = createStore();
    initClient(store);
    connection = connectPlanSocket(store, deps);
    await vi.advanceTimersByTimeAsync(0);
    const socket = FakeWebSocket.last!;
    socket.open();
    socket.closeFromServer();
    expect(store.get(connectionPhaseAtom)).toBe("reconnecting");
    vi.mocked(fetch).mockResolvedValueOnce(
      new Response(JSON.stringify({ error }), { status: 401 }),
    );

    await expect(apiGet("/api/me", youSchema)).resolves.toMatchObject({ status: 401, error });

    expect(store.get(signedOutAtom)).toBe(phase === "signed_out");
    expect(store.get(unauthorizedAtom)).toBe(phase === "unauthorized");
    expect(store.get(connectionPhaseAtom)).toBe(phase);
    await vi.advanceTimersByTimeAsync(30_000);
    expect(fetch).toHaveBeenCalledTimes(2);
  });

  it("signs out on a probe refusal using the connection's store", async () => {
    const store = createStore();
    initClient(createStore());
    vi.mocked(fetch).mockResolvedValueOnce(
      new Response('{"error":"not_signed_in"}', { status: 401 }),
    );
    connection = connectPlanSocket(store, deps);
    await vi.advanceTimersByTimeAsync(30_000);

    expect(store.get(signedOutAtom)).toBe(true);
    expect(store.get(unauthorizedAtom)).toBe(false);
    expect(store.get(connectionPhaseAtom)).toBe("signed_out");
    expect(FakeWebSocket.instances).toHaveLength(0);
    expect(fetch).toHaveBeenCalledOnce();
  });

  it("closes the live socket on a signed-out frame without reconnecting", async () => {
    const store = createStore();
    connection = connectPlanSocket(store, deps);
    await vi.advanceTimersByTimeAsync(0);
    const socket = FakeWebSocket.last!;
    socket.open();
    socket.receiveJson(signedOutJson);

    expect(socket.closed).toBe(true);
    expect(store.get(signedOutAtom)).toBe(true);
    expect(store.get(connectionAtom)).toMatchObject({ phase: "signed_out", everOpen: true });
    socket.closeFromServer();
    await vi.advanceTimersByTimeAsync(30_000);
    expect(fetch).toHaveBeenCalledOnce();
  });
});

describe("project atoms", () => {
  it("starts without a project, selection, kickoff or draft team", () => {
    const store = createStore();
    expect(store.get(projectAtom)).toBeNull();
    expect(store.get(activeFeatureAtom)).toBeNull();
    expect(store.get(checklistAtom)).toBeNull();
    expect(store.get(featuresAtom)).toEqual([]);
    expect(store.get(standaloneAtom)).toEqual([]);
    expect(store.get(movesAtom)).toEqual([]);
    expect(store.get(kickoffAtom)).toBeNull();
    expect(store.get(draftTeamAtom)).toBeNull();
  });

  it("derives the project lists and follows project replacements", () => {
    const store = createStore();
    store.set(projectAtom, project);
    expect(store.get(featuresAtom)).toBe(project.checklists);
    expect(store.get(standaloneAtom)).toBe(project.standalone);
    expect(store.get(movesAtom)).toBe(project.moves);
    store.set(projectAtom, null);
    expect(store.get(featuresAtom)).toEqual([]);
    expect(store.get(standaloneAtom)).toEqual([]);
    expect(store.get(movesAtom)).toEqual([]);
  });

  it("selects the explicit active feature and keeps it across project updates", () => {
    const store = createStore();
    store.set(projectAtom, project);
    store.set(activeFeatureAtom, other.feature);
    expect(store.get(checklistAtom)).toBe(other);
    store.set(projectAtom, null);
    expect(store.get(checklistAtom)).toBeNull();
    expect(store.get(activeFeatureAtom)).toBe(other.feature);
    store.set(projectAtom, project);
    expect(store.get(checklistAtom)).toBe(other);
  });

  it("falls back to the sole checklist when no active feature matches", () => {
    const store = createStore();
    store.set(projectAtom, { ...project, checklists: [demo] });
    expect(store.get(checklistAtom)).toBe(demo);
    store.set(activeFeatureAtom, "missing");
    expect(store.get(checklistAtom)).toBe(demo);
  });

  it("returns null when multiple checklists have no matching selection", () => {
    const store = createStore();
    store.set(projectAtom, project);
    expect(store.get(checklistAtom)).toBeNull();
    store.set(activeFeatureAtom, "missing");
    expect(store.get(checklistAtom)).toBeNull();
  });

  it("writes a single checklist through the compatibility seam", () => {
    const store = createStore();
    store.set(projectAtom, project);
    store.set(checklistAtom, demo);
    expect(store.get(projectAtom)).toEqual({ checklists: [demo], standalone: [], moves: [] });
    expect(store.get(activeFeatureAtom)).toBe(demo.feature);
    expect(store.get(checklistAtom)).toBe(demo);
    store.set(checklistAtom, null);
    expect(store.get(projectAtom)).toEqual({ checklists: [], standalone: [], moves: [] });
    expect(store.get(checklistAtom)).toBeNull();
    expect(store.get(activeFeatureAtom)).toBe(demo.feature);
  });
});

function readyStore() {
  const store = createStore();
  store.set(youAtom, hello.you);
  store.set(serverInfoAtom, { ...hello.server, read_only: [] });
  store.set(authoringAtom, { holder: null });
  return store;
}

describe("authoring atoms", () => {
  it("allows the holder even when read-only or stopping", () => {
    const store = readyStore();
    store.set(authoringAtom, hello.authoring);
    store.set(serverInfoAtom, hello.server);
    store.set(stoppingAtom, true);
    expect(store.get(isHolderAtom)).toBe(true);
    expect(store.get(canAuthorAtom)).toBe(true);
    expect(store.get(authorBlockReasonAtom)).toBeNull();
  });

  it("names another holder", () => {
    const store = readyStore();
    store.set(authoringAtom, {
      holder: { ...hello.authoring.holder!, public_id: "other", name: "Sam" },
    });
    expect(store.get(isHolderAtom)).toBe(false);
    expect(store.get(canAuthorAtom)).toBe(false);
    expect(store.get(authorBlockReasonAtom)).toBe("Sam holds authoring");
  });

  it("allows authoring when free", () => {
    const store = readyStore();
    expect(store.get(canAuthorAtom)).toBe(true);
    expect(store.get(authorBlockReasonAtom)).toBeNull();
  });

  it("reads Read-only alone when the server has a problem, the banner carrying the rest", () => {
    const store = readyStore();
    store.set(serverInfoAtom, hello.server);
    expect(store.get(canAuthorAtom)).toBe(false);
    expect(store.get(authorBlockReasonAtom)).toBe("Read-only");
  });

  it("blocks authoring while stopping", () => {
    const store = readyStore();
    store.set(stoppingAtom, true);
    expect(store.get(canAuthorAtom)).toBe(false);
    expect(store.get(authorBlockReasonAtom)).toBe("loom plan is stopping");
  });

  it("allows hosted authoring with Claude unavailable until the planner stops", () => {
    const store = createStore();
    const server = serverInfoSchema.parse(hostedServer);
    store.set(serverInfoAtom, server);
    store.set(roleFeatureAtom, "demo");
    store.set(featureRolesAtom, new Map([["demo", "editor"]]));
    expect(store.get(canAuthorAtom)).toBe(true);
    expect(store.get(authorBlockReasonAtom)).toBeNull();

    store.set(stoppingAtom, true);
    expect(store.get(canAuthorAtom)).toBe(false);
    expect(store.get(authorBlockReasonAtom)).toBe("The planner is restarting");

    store.set(stoppingAtom, false);
    store.set(serverInfoAtom, { ...server, stopping: true });
    expect(store.get(canAuthorAtom)).toBe(false);
    expect(store.get(authorBlockReasonAtom)).toBe("The planner is restarting");
  });

  it("test_blocks_hosted_authoring_for_missing_and_downgraded_roles", () => {
    const store = createStore();
    store.set(serverInfoAtom, serverInfoSchema.parse(hostedServer));
    store.set(roleFeatureAtom, "demo");
    store.set(featureRolesAtom, new Map([["other", "editor"]]));
    expect(store.get(roleAtom)).toBeNull();
    expect(store.get(canAuthorAtom)).toBe(false);

    store.set(featureRolesAtom, new Map([["demo", "editor"]]));
    expect(store.get(canAuthorAtom)).toBe(true);

    store.set(featureRolesAtom, new Map([["demo", "viewer"]]));
    expect(store.get(canAuthorAtom)).toBe(false);
    store.set(stoppingAtom, true);
    expect(store.get(authorBlockReasonAtom)).toBe("Your role in this feature does not allow this.");
  });

  it("test_uses_planner_level_off_feature_route", () => {
    const store = createStore();
    store.set(serverInfoAtom, serverInfoSchema.parse(hostedServer));
    store.set(activeFeatureAtom, "demo");
    store.set(featureRolesAtom, new Map([["demo", "owner"]]));
    expect(store.get(roleAtom)).toBe("viewer");
    expect(store.get(canAuthorAtom)).toBe(false);

    store.set(
      serverInfoAtom,
      serverInfoSchema.parse({
        ...hostedServer,
        hosted: { ...hostedServer.hosted, level: "owner" },
      }),
    );
    expect(store.get(roleAtom)).toBe("editor");
    expect(store.get(canAuthorAtom)).toBe(true);
  });

  it("test_allows_open_planner_authoring_before_roles_load", () => {
    const store = createStore();
    store.set(
      serverInfoAtom,
      serverInfoSchema.parse({ ...hostedServer, hosted: { ...hostedServer.hosted, open: true } }),
    );
    store.set(roleFeatureAtom, "demo");
    expect(store.get(roleAtom)).toBe("owner");
    expect(store.get(canAuthorAtom)).toBe(true);
  });

  it("test_keeps_solo_holder_rules_without_server_info", () => {
    const store = readyStore();
    store.set(serverInfoAtom, null);
    expect(store.get(roleAtom)).toBe("owner");
    expect(store.get(canAuthorAtom)).toBe(false);

    store.set(authoringAtom, hello.authoring);
    expect(store.get(canAuthorAtom)).toBe(true);
    expect(store.get(authorBlockReasonAtom)).toBeNull();
  });

  it("waits for initial server and authoring state", () => {
    expect(createStore().get(canAuthorAtom)).toBe(false);
  });
});
