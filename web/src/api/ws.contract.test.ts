import { createStore } from "jotai/vanilla";
import { describe, expect, it } from "vitest";

import fixtureJson from "@/api/fixtures/snapshot.json";
import { snapshotSchema } from "@/api/schema";
import { connectStatusSocket, type SocketDeps } from "@/api/ws";
import { connectionAtom, snapshotAtom } from "@/state/atoms";
import { FakeWebSocket } from "@/test/fake-web-socket";

const snapshot = snapshotSchema.parse(fixtureJson);

// Timers are recorded and never fired: the contract needs no reconnect or watchdog check.
function dependencies(): SocketDeps {
  let nextId = 1;
  return {
    WebSocket: FakeWebSocket as unknown as typeof WebSocket,
    location: { protocol: "http:", host: "127.0.0.1:7373" },
    setTimeout: (() => nextId++) as unknown as typeof setTimeout,
    clearTimeout: (() => {}) as unknown as typeof clearTimeout,
    setInterval: (() => nextId++) as unknown as typeof setInterval,
    clearInterval: (() => {}) as unknown as typeof clearInterval,
    now: () => 0,
  };
}

const full = JSON.stringify({ t: "full", snapshot });
const tick = JSON.stringify({ t: "tick", at: "2026-09-04T12:00:01Z", tick_age: 1, stages: {} });

describe("status socket contract", () => {
  it("reports live only after the first applied snapshot", () => {
    FakeWebSocket.reset();
    const store = createStore();
    const dispose = connectStatusSocket(store, dependencies());
    const socket = FakeWebSocket.instances[FakeWebSocket.instances.length - 1];

    socket.open();
    expect(store.get(connectionAtom).phase).toBe("connecting");

    socket.receive(tick);
    expect(store.get(connectionAtom).phase).toBe("connecting");
    expect(store.get(snapshotAtom)).toBeNull();

    socket.receive(full);
    expect(store.get(connectionAtom).phase).toBe("live");
    expect(store.get(snapshotAtom)).not.toBeNull();
    dispose();
  });
});
