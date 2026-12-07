// A follow that moves features survives the feature's index route redirecting to its landing page.
import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { createStore, Provider, useStore } from "jotai";
import { useLayoutEffect } from "react";
import { MemoryRouter, Navigate, Route, Routes, useLocation } from "react-router";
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
  colour: { hue: 207 },
  location: { kind: "page", label: "Product overview" },
  away: false,
};

function Shell() {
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
      <Routes>
        {/* As the planner's FeatureLanding does: the index answers with a stateless redirect. */}
        <Route path="/f/:feature" element={<Navigate to="product" replace />} />
        <Route path="/f/:feature/*" element={null} />
      </Routes>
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

it("test_follow_moved_survives_the_landing_redirect_and_follows_again", async () => {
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
          <Shell />
        </MemoryRouter>
      </Provider>,
    );
    const alpha = { type: "live_presence", feature: "alpha" };
    act(() => socket.receiveJson({ ...alpha, event: "presence_list", entries: [BO] }));
    act(() => socket.receiveJson({ ...alpha, event: "follow", target: "bo" }));
    expect(store.get(followTargetAtom)).toBe("bo");

    act(() =>
      socket.receiveJson({ ...alpha, event: "follow_moved", target: "bo", to_feature: "beta" }),
    );
    const route = () => screen.getByRole("region", { name: "Route" }).textContent ?? "";
    await waitFor(() => expect(route()).toBe("/f/beta/product"));
    await act(async () => {});
    expect(store.get(followTargetAtom)).toBe("bo");

    const before = socket.sentJson().length;
    act(() =>
      socket.receiveJson({
        type: "live_presence",
        feature: "beta",
        event: "presence_list",
        entries: [BO],
      }),
    );
    expect(socket.sentJson().slice(before)).toContainEqual({
      type: "live_presence",
      command: "follow",
      target: "bo",
    });
    expect(store.get(followTargetAtom)).toBe("bo");
  } finally {
    handle.dispose();
  }
});
