import { createStore } from "jotai/vanilla";
import { expect, it, vi } from "vitest";

import server from "@/plan/api/fixtures/server-info-hosted.json";
import { socketCommandSchema } from "@/plan/api/schema";
import { connectPlanSocket } from "@/plan/api/socket";
import {
  anchorsByFeatureAtom,
  followersAtom,
  followMoveAtom,
  followTargetAtom,
  presenceByFeatureAtom,
  presenceRouteFeatureAtom,
} from "@/plan/live/presence-atoms";
import { FakeWebSocket } from "@/test/fake-web-socket";

it("test_socket_routes_all_live_presence_events", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => new Response(JSON.stringify(server))),
  );
  FakeWebSocket.reset();
  const store = createStore();
  store.set(presenceRouteFeatureAtom, "alpha");
  const handle = connectPlanSocket(store, {
    WebSocketImpl: FakeWebSocket as unknown as typeof WebSocket,
  });
  try {
    await vi.waitFor(() => expect(FakeWebSocket.last).toBeDefined());
    const socket = FakeWebSocket.last!;
    socket.open();
    const frame = { type: "live_presence", feature: "alpha" };
    const adaFollows = { followers: [{ person: "ada", name: "Ada" }] };
    const entries = [
      {
        person: "ada",
        name: "Ada",
        role: "editor",
        slot: 1,
        sharing: false,
        claude: false,
        colour: { hue: 207, l: 0 },
        location: { kind: "page", label: "Plans" },
        away: false,
      },
    ];
    socket.receiveJson({ ...frame, event: "presence_list", entries });
    expect(store.get(presenceByFeatureAtom).get("alpha")).toEqual(entries);
    socket.receiveJson({ ...frame, event: "anchors", anchors: [[2, "doc:a.md"]] });
    expect(store.get(anchorsByFeatureAtom).get("alpha")?.get(2)).toBe("doc:a.md");
    socket.receiveJson({ ...frame, event: "following", ...adaFollows });
    expect(store.get(followersAtom)).toEqual({ count: 1, followers: adaFollows.followers });
    socket.receiveJson({ ...frame, event: "follow", target: "ada" });
    expect(store.get(followTargetAtom)).toBe("ada");
    socket.receiveJson({ ...frame, event: "follow_moved", target: "ada", to_feature: "beta" });
    expect(store.get(followMoveAtom)).toEqual({ target: "ada", feature: "beta" });
  } finally {
    handle.dispose();
    vi.unstubAllGlobals();
  }
});

it("test_client_schema_validates_live_presence_commands", () => {
  const command = { type: "live_presence", command: "follow", target: null };
  expect(socketCommandSchema.parse(command)).toEqual(command);
  expect(socketCommandSchema.safeParse({ ...command, target: 7 }).success).toBe(false);
  expect(socketCommandSchema.safeParse({ ...command, extra: true }).success).toBe(false);
});
