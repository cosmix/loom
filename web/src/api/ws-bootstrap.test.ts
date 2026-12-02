import { createStore } from "jotai/vanilla";
import { afterEach, expect, it, vi } from "vitest";
import fixtureJson from "@/api/fixtures/snapshot.json";
import { snapshotSchema } from "@/api/schema";
import { connectStatusSocket } from "@/api/ws";
import { connectionAtom, snapshotAtom } from "@/state/atoms";
import { FakeWebSocket } from "@/test/fake-web-socket";

const fixture = snapshotSchema.parse(fixtureJson);
const full = (snapshot: unknown) => ({ t: "full", snapshot });
const tick = (at: string) => ({ t: "tick", at, tick_age: 1, stages: {} });
const state = (at: string) => ({ t: "state", at, notice: "early" });

function setup() {
  vi.useFakeTimers();
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  const request = vi.fn();
  vi.stubGlobal("fetch", request);
  const store = createStore();
  const dispose = connectStatusSocket(store, {
    WebSocket: FakeWebSocket as unknown as typeof WebSocket,
    location: { protocol: "http:", host: "test" },
  });
  return { store, dispose, request, socket: FakeWebSocket.instances[0] };
}

afterEach(() => {
  FakeWebSocket.reset();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

it("takes its first snapshot from the socket and requests nothing", () => {
  const { store, dispose, request, socket } = setup();

  expect(request).not.toHaveBeenCalled();
  expect(store.get(snapshotAtom)).toBeNull();
  socket.open();
  socket.receiveJson(full(fixture));

  expect(store.get(snapshotAtom)).toEqual(fixture);
  expect(request).not.toHaveBeenCalled();
  dispose();
});

it("ignores a tick or state before the socket's first full", () => {
  const { store, dispose, socket } = setup();
  socket.open();

  socket.receiveJson(tick("2099-01-01T00:00:00Z"));
  socket.receiveJson(state("2099-01-01T00:00:00Z"));
  expect(store.get(snapshotAtom)).toBeNull();
  expect(store.get(connectionAtom).phase).toBe("connecting");

  socket.receiveJson(full(fixture));
  expect(store.get(connectionAtom).phase).toBe("live");
  socket.receiveJson(tick("2099-01-01T00:00:01Z"));
  expect(store.get(snapshotAtom)?.generated_at).toBe("2099-01-01T00:00:01Z");
  dispose();
});

it("a reconnected socket must send its own full before deltas apply", async () => {
  const { store, dispose, socket } = setup();
  socket.open();
  socket.receiveJson(full(fixture));
  socket.closeFromServer(1006, "closed");
  await vi.advanceTimersByTimeAsync(1000);
  const second = FakeWebSocket.instances[1];
  second.open();

  second.receiveJson(tick("2099-01-01T00:00:00Z"));
  expect(store.get(snapshotAtom)).toEqual(fixture);

  const newer = { ...fixture, generated_at: "2099-01-01T00:00:01Z", version: "newer" };
  second.receiveJson(full(newer));
  expect(store.get(snapshotAtom)).toEqual(newer);
  dispose();
});

it.each(["disconnect", "reconnect", "dispose"])(
  "ignores a superseded socket's frames after %s",
  async (operation) => {
    const { store, dispose, socket } = setup();
    socket.open();
    socket.receiveJson(full(fixture));
    if (operation === "dispose") dispose();
    else socket.closeFromServer(1006, "closed");
    if (operation === "reconnect") {
      await vi.advanceTimersByTimeAsync(1000);
      FakeWebSocket.instances[1].open();
    }
    const phase = store.get(connectionAtom);

    socket.open();
    socket.receiveJson(full({ ...fixture, generated_at: "2099-01-01T00:00:00Z" }));

    expect(store.get(connectionAtom)).toEqual(phase);
    expect(store.get(snapshotAtom)).toEqual(fixture);
    dispose();
  },
);
