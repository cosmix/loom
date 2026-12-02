import { createStore } from "jotai/vanilla";
import { describe, expect, it } from "vitest";

import fixtureJson from "@/api/fixtures/snapshot.json";
import { snapshotSchema } from "@/api/schema";
import { connectStatusSocket, type SocketDeps } from "@/api/ws";

const snapshot = snapshotSchema.parse(fixtureJson);
const full = JSON.stringify({ t: "full", snapshot });

// Declared here: this contract is frozen before the shared fakes in web/src/test exist.
class BackoffSocket {
  static instances: BackoffSocket[] = [];
  onclose: ((event: CloseEvent) => void) | null = null;
  onerror: ((event: Event) => void) | null = null;
  onmessage: ((event: MessageEvent) => void) | null = null;
  onopen: ((event: Event) => void) | null = null;
  readonly url: string;

  constructor(url: string) {
    this.url = url;
    BackoffSocket.instances.push(this);
  }

  close(): void {}

  open(): void {
    this.onopen?.(new Event("open"));
  }

  receive(data: string): void {
    this.onmessage?.({ data } as MessageEvent);
  }

  closeFromServer(): void {
    this.onclose?.({ code: 1006, reason: "" } as CloseEvent);
  }
}

interface Scheduled {
  run: () => void;
  delay: number;
}

function recordingDeps(scheduled: Scheduled[]): SocketDeps {
  let nextId = 1;
  const record = (run: () => void, delay: number) => {
    scheduled.push({ run, delay });
    return nextId++;
  };
  return {
    WebSocket: BackoffSocket as unknown as typeof WebSocket,
    location: { protocol: "http:", host: "127.0.0.1:7373" },
    setTimeout: record as unknown as typeof setTimeout,
    clearTimeout: (() => {}) as unknown as typeof clearTimeout,
    setInterval: (() => nextId++) as unknown as typeof setInterval,
    clearInterval: (() => {}) as unknown as typeof clearInterval,
    now: () => 0,
  };
}

function latest(): BackoffSocket {
  return BackoffSocket.instances[BackoffSocket.instances.length - 1];
}

describe("status socket backoff contract", () => {
  it("resets the retry delay on the first applied frame, not on open", () => {
    BackoffSocket.instances = [];
    const scheduled: Scheduled[] = [];
    const dispose = connectStatusSocket(createStore(), recordingDeps(scheduled));

    latest().open();
    latest().closeFromServer();
    expect(scheduled.map((entry) => entry.delay)).toEqual([1000]);

    scheduled[0].run();
    latest().open();
    latest().closeFromServer();
    expect(scheduled.map((entry) => entry.delay)).toEqual([1000, 2000]);

    scheduled[1].run();
    latest().open();
    latest().receive(full);
    latest().closeFromServer();
    expect(BackoffSocket.instances).toHaveLength(3);
    expect(scheduled.map((entry) => entry.delay)).toEqual([1000, 2000, 1000]);
    dispose();
  });
});
