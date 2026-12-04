import "fake-indexeddb/auto";
import { createStore } from "jotai/vanilla";
import * as encoding from "lib0/encoding";
import * as Y from "yjs";
import { afterEach, vi } from "vitest";

import hostedFixture from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { connectionAtom, planSocketAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { encodeFrame, FrameKind } from "./frames";
import { openLiveDoc, setIncarnationChangeHandler, type LiveDocHandle } from "./provider";

export const PATH = "product/f/a.md";
export const OPEN = { type: "live", command: "open", path: PATH };
export const close = (channel: number) => ({ type: "live", command: "close", channel });
const cleanup: (() => void)[] = [];

afterEach(() => {
  while (cleanup.length > 0) cleanup.pop()?.();
  setIncarnationChangeHandler();
  vi.unstubAllGlobals();
  sessionStorage.clear();
});

export function testClient() {
  const store = createStore();
  const setPhase = (phase: "open" | "connecting" | "reconnecting") => {
    store.set(connectionAtom, (current) => ({ ...current, phase }));
  };
  const fake = fakePlanSocket({ sendResult: () => store.get(connectionAtom).phase === "open" });
  store.set(planSocketAtom, fake.socket);
  setPhase("open");
  cleanup.push(fake.socket.dispose);
  function acquire(path = PATH) {
    let active = openLiveDoc(store, path);
    const first = active;
    let unsubscribe: () => void;
    function follow(next: LiveDocHandle) {
      unsubscribe?.();
      active = next;
      unsubscribe = active.onReplaced(follow);
    }
    follow(active);
    cleanup.push(() => {
      unsubscribe();
      active.close();
    });
    return first;
  }
  return {
    ...fake,
    store,
    setPhase,
    acquire,
    opened(channel: number, incarnation = "first", editable = true) {
      fake.receive({ type: "live", event: "opened", path: PATH, channel, incarnation, editable });
    },
    inbound(channel: number, write: (encoder: encoding.Encoder) => void) {
      const encoder = encoding.createEncoder();
      write(encoder);
      const frame = encodeFrame(FrameKind.Sync, channel, encoding.toUint8Array(encoder));
      fake.receiveBinary(frame.slice().buffer);
    },
  };
}

export function serverDoc(initial: string) {
  const doc = new Y.Doc();
  doc.getText("text").insert(0, initial);
  cleanup.push(() => doc.destroy());
  return doc;
}

export function hostedClient() {
  const client = testClient();
  const info = serverInfoSchema.parse(hostedFixture);
  client.store.set(serverInfoAtom, info);
  client.store.set(youAtom, info.you);
  return client;
}
