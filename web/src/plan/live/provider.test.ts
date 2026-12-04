import { createStore } from "jotai/vanilla";
import { toBase64 } from "lib0/buffer";
import * as decoding from "lib0/decoding";
import * as encoding from "lib0/encoding";
import { Awareness, encodeAwarenessUpdate } from "y-protocols/awareness";
import * as sync from "y-protocols/sync";
import * as Y from "yjs";
import { afterEach, expect, it, vi } from "vitest";

import { connectionAtom, planSocketAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { decodeFrame, encodeFrame, FrameKind } from "./frames";
import {
  openLiveDoc,
  ORIGIN_LOCAL,
  setIncarnationChangeHandler,
  type LiveDocHandle,
} from "./provider";

const PATH = "product/f/a.md";
const OPEN = { type: "live", command: "open", path: PATH };
const close = (channel: number) => ({ type: "live", command: "close", channel });
const cleanup: (() => void)[] = [];

afterEach(() => {
  while (cleanup.length > 0) cleanup.pop()?.();
  setIncarnationChangeHandler(() => {});
});

function testClient() {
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

function serverDoc(initial: string) {
  const doc = new Y.Doc();
  doc.getText("text").insert(0, initial);
  cleanup.push(() => doc.destroy());
  return doc;
}

it("test_sync_lifecycle_with_remote_updates_and_awareness", async () => {
  const client = testClient();
  const server = serverDoc("server text");
  const handle = client.acquire();
  const synced = vi.fn();
  void handle.synced.then(synced);
  expect(handle.incarnation).toBe("");
  expect(handle.editable).toBe(false);
  expect(client.store.get(handle.status)).toBe("saved");
  client.opened(0);
  expect(handle.incarnation).toBe("first");
  expect(handle.editable).toBe(true);

  const remoteOrigin = vi.fn();
  handle.ydoc.on("update", (_update, origin) => remoteOrigin(origin));
  client.sendBinary.mockClear();
  client.inbound(0, (encoder) => sync.writeUpdate(encoder, Y.encodeStateAsUpdate(server)));
  await Promise.resolve();
  expect(synced).not.toHaveBeenCalled();
  expect(remoteOrigin).toHaveBeenCalledWith(expect.any(Symbol));
  expect(client.sendBinary).not.toHaveBeenCalled();
  client.inbound(0, (encoder) => sync.writeSyncStep2(encoder, server));
  await handle.synced;
  expect(handle.ytext.toString()).toBe("server text");

  const awareness = new Awareness(server);
  awareness.setLocalState({ cursor: null });
  const update = encodeAwarenessUpdate(awareness, [server.clientID]);
  client.receiveBinary(encodeFrame(FrameKind.DocAwareness, 0, update).slice().buffer);
  expect(handle.awareness.getStates().get(server.clientID)).toEqual({ cursor: null });
  expect(client.sendBinary).not.toHaveBeenCalled();
  handle.awareness.setLocalStateField("cursor", null);
  expect(decodeFrame(client.sendBinary.mock.calls[0][0])?.kind).toBe(FrameKind.DocAwareness);

  const destroyed = vi.fn();
  const awarenessDestroyed = vi.fn();
  handle.ydoc.on("destroy", destroyed);
  handle.awareness.on("destroy", awarenessDestroyed);
  handle.close();
  expect(client.sent).toEqual([OPEN, close(0)]);
  expect(destroyed).toHaveBeenCalledTimes(1);
  expect(awarenessDestroyed).toHaveBeenCalledTimes(1);
  expect(client.count("live")).toBe(0);
  expect(client.resyncCount()).toBe(0);
});

it("test_share_document_until_last_holder_closes", () => {
  const client = testClient();
  const first = client.acquire();
  const second = client.acquire();
  expect(first).toBe(second);
  expect(client.sent).toEqual([OPEN]);
  client.opened(4);
  first.close();
  expect(first.ydoc.isDestroyed).toBe(false);
  expect(client.sent).toEqual([OPEN]);
  second.close();
  expect(first.ydoc.isDestroyed).toBe(true);
  expect(client.sent).toEqual([OPEN, close(4)]);
  expect(client.acquire()).not.toBe(first);
});

it("test_close_channel_when_open_completes_after_last_release", () => {
  const client = testClient();
  const handle = client.acquire();
  handle.close();
  expect(handle.ydoc.isDestroyed).toBe(true);
  expect(client.sent).toEqual([OPEN]);
  client.opened(4);
  expect(client.sent).toEqual([OPEN, close(4)]);
  expect(client.count("live")).toBe(0);
});

it("test_replace_refused_edit_and_keep_both_holders", async () => {
  const client = testClient();
  const server = serverDoc("server text");
  const old = client.acquire();
  const other = client.acquire();
  client.opened(3);
  client.inbound(3, (encoder) => sync.writeSyncStep2(encoder, server));
  await old.synced;
  const replaced = vi.fn<(next: LiveDocHandle) => void>();
  const otherReplaced = vi.fn();
  old.onReplaced(replaced);
  other.onReplaced(otherReplaced);
  old.ytext.insert(0, "rejected ");
  client.receive({ type: "live", event: "edit_refused", channel: 3, reason: "role" });
  expect(old.ydoc.isDestroyed).toBe(true);
  expect(old.awareness.getLocalState()).toBeNull();
  expect(client.sent).toEqual([OPEN, close(3), OPEN]);
  expect(replaced).toHaveBeenCalledTimes(1);
  const [[next]] = replaced.mock.calls;
  expect(otherReplaced).toHaveBeenCalledWith(next);

  client.receive({ type: "live", event: "edit_refused", channel: 3, reason: "role" });
  client.opened(8, "first", false);
  client.sendBinary.mockClear();
  client.inbound(8, (encoder) => sync.writeSyncStep1(encoder, server));
  expect(client.sendBinary).not.toHaveBeenCalled();
  client.inbound(8, (encoder) => sync.writeSyncStep2(encoder, server));
  await next.synced;
  expect(next.ytext.toString()).toBe("server text");
  expect(next.editable).toBe(false);
  old.close();
  expect(client.acquire()).toBe(next);
  next.close();
  next.close();
  expect(next.ydoc.isDestroyed).toBe(false);
  next.close();
  expect(next.ydoc.isDestroyed).toBe(true);
  expect(client.sent).toEqual([OPEN, close(3), OPEN, close(8)]);
});

it("test_resync_same_incarnation_replays_offline_edits", async () => {
  const client = testClient();
  const server = serverDoc("base");
  const handle = client.acquire();
  const replaced = vi.fn();
  handle.onReplaced(replaced);
  client.opened(1);
  client.inbound(1, (encoder) => sync.writeSyncStep2(encoder, server));
  await handle.synced;
  client.sendBinary.mockClear();

  client.setPhase("reconnecting");
  handle.ydoc.transact(() => handle.ytext.insert(4, " offline"), ORIGIN_LOCAL);
  expect(client.sendBinary).not.toHaveBeenCalled();
  client.setPhase("open");
  client.resync();
  expect(client.sent).toEqual([OPEN, OPEN]);
  client.opened(2);
  client.sendBinary.mockClear();
  client.inbound(2, (encoder) => sync.writeSyncStep1(encoder, server));
  const frame = decodeFrame(client.sendBinary.mock.calls[0][0]);
  expect(frame?.channel).toBe(2);
  const decoder = decoding.createDecoder(frame!.payload);
  expect(decoding.readVarUint(decoder)).toBe(sync.messageYjsSyncStep2);
  sync.readSyncStep2(decoder, server, "test client");
  expect(server.getText("text").toString()).toBe("base offline");
  expect(replaced).not.toHaveBeenCalled();
  expect(handle.ydoc.isDestroyed).toBe(false);
});

it("test_replace_incarnation_without_uploading_offline_edits", async () => {
  const client = testClient();
  const previous = serverDoc("base");
  const nextServer = serverDoc("fresh");
  const handle = client.acquire();
  const replaced = vi.fn<(next: LiveDocHandle) => void>();
  const changed = vi.fn();
  handle.onReplaced(replaced);
  setIncarnationChangeHandler(changed);
  client.opened(1);
  client.inbound(1, (encoder) => sync.writeSyncStep2(encoder, previous));
  await handle.synced;

  client.setPhase("reconnecting");
  handle.ytext.insert(4, " offline");
  client.setPhase("open");
  client.resync();
  client.sendBinary.mockClear();
  client.opened(2, "second");
  client.inbound(2, (encoder) => sync.writeSyncStep1(encoder, nextServer));
  expect(client.sendBinary).not.toHaveBeenCalled();
  expect(client.sent).toEqual([OPEN, OPEN, OPEN, close(2)]);
  expect(handle.ydoc.isDestroyed).toBe(true);
  expect(changed).toHaveBeenCalledExactlyOnceWith({
    path: PATH,
    previousIncarnation: "first",
    incarnation: "second",
    base: "base",
    mine: "base offline",
  });
  expect(replaced).toHaveBeenCalledTimes(1);
  const [[next]] = replaced.mock.calls;
  client.opened(3, "second");
  client.inbound(3, (encoder) => sync.writeSyncStep2(encoder, nextServer));
  await next.synced;
  expect(next.ytext.toString()).toBe("fresh");
  expect(client.acquire()).toBe(next);
});

it("test_deliver_ack_only_to_subscribers_of_matching_channel", () => {
  const client = testClient();
  const handle = client.acquire();
  const listener = vi.fn();
  const stop = handle.onAck(listener);
  client.opened(256);
  handle.ytext.insert(0, "local");
  const vector = Y.encodeStateVector(handle.ydoc);
  const ack = { type: "live", event: "ack", state_vector: toBase64(vector) } as const;
  client.receive({ ...ack, channel: 255 });
  expect(listener).not.toHaveBeenCalled();
  client.receive({ ...ack, channel: 256 });
  expect(listener).toHaveBeenCalledExactlyOnceWith(vector);
  stop();
  client.receive({ ...ack, channel: 256 });
  expect(listener).toHaveBeenCalledTimes(1);
});

it("test_keep_acknowledged_base_for_incarnation_change", async () => {
  const client = testClient();
  const server = serverDoc("base");
  const handle = client.acquire();
  const changed = vi.fn();
  setIncarnationChangeHandler(changed);
  client.opened(1);
  client.inbound(1, (encoder) => sync.writeSyncStep2(encoder, server));
  await handle.synced;

  handle.ytext.insert(4, " saved");
  const receipt = toBase64(Y.encodeStateVector(handle.ydoc));
  const acknowledge = () =>
    client.receive({ type: "live", event: "ack", channel: 1, state_vector: receipt });
  acknowledge();
  handle.ytext.insert(10, " pending");
  acknowledge();
  client.resync();
  client.opened(2, "second");
  expect(changed).toHaveBeenCalledWith(
    expect.objectContaining({ base: "base saved", mine: "base saved pending" }),
  );
});

it("test_retry_initial_open_after_unsent_command_and_reject_open_refusal", async () => {
  const client = testClient();
  client.setPhase("connecting");
  const handle = client.acquire();
  expect(client.sent).toEqual([OPEN]);
  client.setPhase("open");
  client.receive({ type: "hello" });
  expect(client.sent).toEqual([OPEN, OPEN]);
  client.receive({ type: "live", event: "refused", path: PATH, reason: "missing" });
  await expect(handle.synced).rejects.toThrow("missing");
  expect(handle.editable).toBe(false);
});
