import { createStore } from "jotai/vanilla";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { connectStatusSocket } from "@/api/ws";

// Declared here: this contract is frozen before the shared fakes in web/src/test exist.
class ThrowOnceSocket {
  static calls = 0;
  onclose: ((event: CloseEvent) => void) | null = null;
  onerror: ((event: Event) => void) | null = null;
  onmessage: ((event: MessageEvent) => void) | null = null;
  onopen: ((event: Event) => void) | null = null;
  readonly url: string;

  constructor(url: string) {
    ThrowOnceSocket.calls += 1;
    if (ThrowOnceSocket.calls === 1) {
      throw new Error("socket unavailable");
    }
    this.url = url;
  }

  close(): void {}
}

beforeEach(() => {
  vi.useFakeTimers();
  ThrowOnceSocket.calls = 0;
});

afterEach(() => {
  vi.useRealTimers();
});

describe("status socket reconnect contract", () => {
  it("retries after the WebSocket constructor throws", () => {
    const store = createStore();
    let dispose: (() => void) | undefined;

    expect(() => {
      dispose = connectStatusSocket(store, {
        WebSocket: ThrowOnceSocket as unknown as typeof WebSocket,
      });
    }).not.toThrow();
    expect(ThrowOnceSocket.calls).toBe(1);

    vi.advanceTimersByTime(1000);
    expect(ThrowOnceSocket.calls).toBe(2);
    dispose?.();
  });
});
