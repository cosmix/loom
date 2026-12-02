import { createStore } from "jotai/vanilla";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import hello from "@/plan/api/fixtures/hello.json";
import presence from "@/plan/api/fixtures/presence.json";
import server from "@/plan/api/fixtures/server-info.json";
import { connectPlanSocket } from "@/plan/api/socket";
import { connectionAtom, connectionPhaseAtom } from "@/plan/state/atoms";

// Declared here: this contract is frozen before the shared fakes in web/src/test exist.
class PhaseContractSocket {
  static instances: PhaseContractSocket[] = [];
  onopen: (() => void) | null = null;
  onclose: (() => void) | null = null;
  onerror: (() => void) | null = null;
  onmessage: ((event: { data: string }) => void) | null = null;
  readyState = 0;
  readonly url: string;
  constructor(url: string) {
    this.url = url;
    PhaseContractSocket.instances.push(this);
  }
  open(): void {
    this.readyState = 1;
    this.onopen?.();
  }
  close(): void {
    this.readyState = 3;
  }
  send(): void {}
  receive(frame: unknown): void {
    this.onmessage?.({ data: JSON.stringify(frame) });
  }
}

const deps = { WebSocketImpl: PhaseContractSocket as unknown as typeof WebSocket };

beforeEach(() => {
  vi.useFakeTimers();
  PhaseContractSocket.instances = [];
  vi.stubGlobal(
    "fetch",
    vi.fn().mockImplementation(async () => new Response(JSON.stringify(server))),
  );
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("connection phase contract", () => {
  it("valid frames notify connectionAtom subscribers but not connectionPhaseAtom subscribers", async () => {
    const store = createStore();
    const handle = connectPlanSocket(store, deps);
    await vi.advanceTimersByTimeAsync(0);
    const socket = PhaseContractSocket.instances[0];
    socket.open();
    socket.receive(hello);
    const phase = store.get(connectionPhaseAtom);

    const onPhase = vi.fn();
    const onConnection = vi.fn();
    store.sub(connectionPhaseAtom, onPhase);
    store.sub(connectionAtom, onConnection);

    for (let index = 0; index < 3; index += 1) {
      await vi.advanceTimersByTimeAsync(10);
      socket.receive({ type: "presence", ...presence });
    }

    expect(onConnection).toHaveBeenCalledTimes(3);
    expect(onPhase).not.toHaveBeenCalled();
    expect(store.get(connectionPhaseAtom)).toBe(phase);
    expect(store.get(connectionPhaseAtom)).toBe(store.get(connectionAtom).phase);
    handle.dispose();
  });
});
