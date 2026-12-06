// Contract for following across features (D9): a `follow_moved` message from the server takes
// the follower to the followed person's new feature and keeps following them there.
import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { createStore, Provider, useStore } from "jotai";
import { useLayoutEffect } from "react";
import { MemoryRouter, useLocation } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import server from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { connectPlanSocket } from "@/plan/api/socket";
import { serverInfoAtom } from "@/plan/state/atoms";
import { FakeWebSocket } from "@/test/fake-web-socket";

import { FollowController } from "./follow";
import { followTargetAtom, presenceRouteFeatureAtom } from "./presence-atoms";

const BO = {
  person: "bo",
  name: "Bo",
  role: "editor",
  slot: 10,
  sharing: false,
  claude: false,
  colour: { index: 4 },
  location: { kind: "page", label: "Product overview" },
  away: false,
};

/** The follow controller for the feature in the route, as the planner shell mounts it. */
function Routed() {
  const store = useStore();
  const { pathname } = useLocation();
  const feature = /^\/f\/([^/]+)/.exec(pathname)?.[1] ?? null;
  useLayoutEffect(() => store.set(presenceRouteFeatureAtom, feature), [store, feature]);
  return (
    <>
      <FollowController feature={feature} ownId="ada" />
      <div role="region" aria-label="Route">
        {pathname}
      </div>
    </>
  );
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  localStorage.clear();
  sessionStorage.clear();
});

it("test_follow_moved_navigates_to_the_new_feature_and_keeps_following", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => new Response(JSON.stringify(server))),
  );
  FakeWebSocket.reset();
  const store = createStore();
  store.set(serverInfoAtom, serverInfoSchema.parse(server));
  store.set(presenceRouteFeatureAtom, "alpha");
  const handle = connectPlanSocket(store, {
    WebSocketImpl: FakeWebSocket as unknown as typeof WebSocket,
  });
  try {
    await vi.waitFor(() => expect(FakeWebSocket.last).toBeDefined());
    const socket = FakeWebSocket.last!;
    socket.open();
    render(
      <Provider store={store}>
        <MemoryRouter initialEntries={["/f/alpha/product"]}>
          <Routed />
        </MemoryRouter>
      </Provider>,
    );
    const frame = { type: "live_presence", feature: "alpha" };
    act(() => socket.receiveJson({ ...frame, event: "presence_list", entries: [BO] }));
    act(() => socket.receiveJson({ ...frame, event: "follow", target: "bo" }));
    expect(store.get(followTargetAtom)).toBe("bo");

    act(() =>
      socket.receiveJson({ ...frame, event: "follow_moved", target: "bo", to_feature: "beta" }),
    );
    const route = () => screen.getByRole("region", { name: "Route" }).textContent ?? "";
    await waitFor(() => expect(route()).toMatch(/^\/f\/beta(\/|$)/));
    await act(async () => {});
    expect(store.get(followTargetAtom)).toBe("bo");
  } finally {
    handle.dispose();
  }
});
