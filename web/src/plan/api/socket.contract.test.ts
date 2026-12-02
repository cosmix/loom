import { createStore } from "jotai/vanilla";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import hello from "@/plan/api/fixtures/hello.json";
import server from "@/plan/api/fixtures/server-info.json";
import { connectPlanSocket } from "@/plan/api/socket";
import { connectionAtom } from "@/plan/state/atoms";
import { FakeWebSocket } from "@/test/fake-web-socket";

const deps = { WebSocketImpl: FakeWebSocket as unknown as typeof WebSocket };

beforeEach(() => {
  vi.useFakeTimers();
  FakeWebSocket.reset();
  vi.stubGlobal(
    "fetch",
    vi.fn().mockImplementation(async () => new Response(JSON.stringify(server))),
  );
  vi.spyOn(console, "warn").mockImplementation(() => {});
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

const INVALID_FRAMES = ["not json", JSON.stringify({ type: "presence", entries: [], extra: true })];

describe("plan socket contract", () => {
  it("an invalid frame surfaces as a connection problem", async () => {
    for (const raw of INVALID_FRAMES) {
      FakeWebSocket.reset();
      const store = createStore();
      const handle = connectPlanSocket(store, deps);
      await vi.advanceTimersByTimeAsync(0);
      const socket = FakeWebSocket.instances[0];
      socket.open();
      socket.receiveJson(hello);

      socket.receive(raw);

      expect(socket.readyState, raw).toBe(3);
      expect(store.get(connectionAtom).phase, raw).toBe("reconnecting");
      await vi.advanceTimersByTimeAsync(1000);
      expect(FakeWebSocket.instances.length, raw).toBeGreaterThanOrEqual(2);
      handle.dispose();
    }
  });
});
