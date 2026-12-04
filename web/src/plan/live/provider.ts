import { atom, type Atom } from "jotai/vanilla";
import { fromBase64 } from "lib0/buffer";
import * as decoding from "lib0/decoding";
import * as encoding from "lib0/encoding";
import { applyAwarenessUpdate, Awareness, encodeAwarenessUpdate } from "y-protocols/awareness";
import * as sync from "y-protocols/sync";
import * as Y from "yjs";

import type { LiveMessage } from "@/plan/api/schema";
import { getPlanSocket } from "@/plan/api/socket";
import { connectionPhaseAtom, planSocketAtom } from "@/plan/state/atoms";
import type { Store } from "@/state/store";

import { decodeFrame, encodeFrame, FrameKind } from "./frames";

type LiveStatus = "saved" | "saving" | "offline" | "cant-write";
type IncarnationChange = {
  path: string;
  previousIncarnation: string;
  incarnation: string;
  base: string;
  mine: string;
};

export interface LiveDocHandle {
  readonly path: string;
  readonly ydoc: Y.Doc;
  readonly ytext: Y.Text;
  readonly awareness: Awareness;
  readonly incarnation: string;
  readonly editable: boolean;
  readonly synced: Promise<void>;
  readonly status: Atom<LiveStatus>;
  onAck(fn: (stateVector: Uint8Array) => void): () => void;
  /** Fires once, after the provider closed this handle and opened the path again. */
  onReplaced(fn: (next: LiveDocHandle) => void): () => void;
  close(): void;
}

export const ORIGIN_LOCAL: unique symbol = Symbol("live local");
const ORIGIN_REMOTE = Symbol("live remote");
const sessions = new WeakMap<Store, LiveSession>();
let onIncarnationChange: ((change: IncarnationChange) => void) | undefined;

export function setIncarnationChangeHandler(fn: (change: IncarnationChange) => void): void {
  onIncarnationChange = fn;
}

type PlanSocket = NonNullable<ReturnType<typeof getPlanSocket>>;
type Opened = Extract<LiveMessage, { event: "opened" }>;
type AwarenessUpdate = { added: number[]; updated: number[]; removed: number[] };

export function isLiveDocOpen(store: Store, path: string): boolean {
  return sessions.get(store)?.has(path) ?? false;
}

export function openLiveDoc(store: Store, path: string): LiveDocHandle {
  let session = sessions.get(store);
  if (!session) {
    const socket = getPlanSocket(store) ?? store.get(planSocketAtom);
    if (!socket) throw new Error("Opening a live document requires the planning socket");
    session = new LiveSession(store, socket);
    sessions.set(store, session);
  }
  return session.acquire(path);
}

class LiveSession {
  readonly socket: PlanSocket;
  private readonly docs = new Map<string, LiveDocument>();
  private readonly pending = new Set<string>();
  private readonly unsubscribe: (() => void)[];
  private readonly store: Store;

  constructor(store: Store, socket: PlanSocket) {
    this.store = store;
    this.socket = socket;
    this.unsubscribe = [
      socket.subscribe("live", (message) => this.receive(message)),
      socket.onBinary((bytes) => this.receiveBinary(bytes)),
      socket.onResync(() => {
        for (const doc of this.docs.values()) doc.channel = undefined;
        this.openUnbound();
      }),
      // Initial opens issued before the socket is ready need the first hello.
      socket.subscribe("hello", () => this.openUnbound()),
      store.sub(connectionPhaseAtom, () => {
        if (store.get(connectionPhaseAtom) === "open") return;
        this.pending.clear();
        for (const doc of this.docs.values()) doc.channel = undefined;
        this.stopIfIdle();
      }),
    ];
  }

  has(path: string): boolean {
    return this.docs.has(path);
  }

  acquire(path: string): LiveDocument {
    const current = this.docs.get(path);
    if (current) {
      current.holders += 1;
      return current;
    }
    const doc = new LiveDocument(this, path);
    this.docs.set(path, doc);
    this.requestOpen(doc);
    return doc;
  }

  release(doc: LiveDocument): void {
    if (this.docs.get(doc.path) !== doc || --doc.holders > 0) return;
    this.docs.delete(doc.path);
    this.destroy(doc);
    doc.replacementListeners.clear();
    this.stopIfIdle();
  }

  private stopIfIdle(): void {
    // Drain in-flight opens even if the last holder closed before the reply.
    if (this.docs.size || this.pending.size || sessions.get(this.store) !== this) return;
    sessions.delete(this.store);
    for (const stop of this.unsubscribe) stop();
  }

  private openUnbound(): void {
    for (const doc of this.docs.values()) {
      if (doc.channel === undefined) this.requestOpen(doc);
    }
  }

  private requestOpen(doc: LiveDocument): void {
    if (this.pending.has(doc.path)) return;
    this.pending.add(doc.path);
    if (!this.socket.send({ type: "live", command: "open", path: doc.path })) {
      this.pending.delete(doc.path);
    }
  }

  private closeChannel(channel: number): void {
    this.socket.send({ type: "live", command: "close", channel });
  }

  private destroy(doc: LiveDocument): void {
    const { channel } = doc;
    doc.destroy();
    if (channel !== undefined) this.closeChannel(channel);
  }

  private replace(doc: LiveDocument, interimChannel?: number): void {
    const next = new LiveDocument(this, doc.path);
    next.holders = doc.holders;
    this.docs.set(doc.path, next);
    this.destroy(doc);
    this.requestOpen(next);
    // Keep the new incarnation alive until the replacement subscribes to it.
    if (interimChannel !== undefined) this.closeChannel(interimChannel);
    const listeners = [...doc.replacementListeners];
    doc.replacementListeners.clear();
    for (const fn of listeners) fn(next);
  }

  private opened(message: Opened): void {
    if (!this.pending.delete(message.path)) return;
    const doc = this.docs.get(message.path);
    if (!doc) {
      this.closeChannel(message.channel);
      this.stopIfIdle();
      return;
    }
    if (doc.incarnation && doc.incarnation !== message.incarnation) {
      const change = {
        path: doc.path,
        previousIncarnation: doc.incarnation,
        incarnation: message.incarnation,
        base: doc.lastSyncedText,
        mine: doc.ytext.toString(),
      };
      this.replace(doc, message.channel);
      onIncarnationChange?.(change);
      return;
    }
    doc.channel = message.channel;
    doc.startSync(message);
  }

  private receive(message: LiveMessage): void {
    switch (message.event) {
      case "opened":
        this.opened(message);
        break;
      case "refused": {
        if (!this.pending.delete(message.path)) break;
        this.docs.get(message.path)?.failSync(message.reason);
        this.stopIfIdle();
        break;
      }
      case "edit_refused": {
        const doc = this.onChannel(message.channel);
        if (doc) this.replace(doc);
        break;
      }
      case "ack":
        this.onChannel(message.channel)?.ack(fromBase64(message.state_vector));
        break;
    }
  }

  private onChannel(channel: number): LiveDocument | undefined {
    for (const doc of this.docs.values()) {
      if (doc.channel === channel) return doc;
    }
  }

  private receiveBinary(bytes: ArrayBuffer): void {
    const frame = decodeFrame(bytes);
    if (frame) this.onChannel(frame.channel)?.receive(frame.kind, frame.payload);
  }
}

class LiveDocument implements LiveDocHandle {
  readonly path: string;
  readonly ydoc = new Y.Doc();
  readonly ytext = this.ydoc.getText("text");
  readonly awareness = new Awareness(this.ydoc);
  readonly status = atom<LiveStatus>("saved");
  private resolveSync!: () => void;
  private rejectSync!: (error: Error) => void;
  readonly synced = new Promise<void>((resolve, reject) => {
    this.resolveSync = resolve;
    this.rejectSync = reject;
  });
  incarnation = "";
  editable = false;
  channel: number | undefined;
  holders = 1;
  lastSyncedText = "";
  private dirty = false;
  private pendingClock: number | undefined;
  private receivedStep2 = false;
  private readonly session: LiveSession;
  private readonly ackListeners = new Set<(stateVector: Uint8Array) => void>();
  readonly replacementListeners = new Set<(next: LiveDocHandle) => void>();

  constructor(session: LiveSession, path: string) {
    this.session = session;
    this.path = path;
    // A holder can close without awaiting initial sync.
    void this.synced.catch(() => {});
    this.ydoc.on("update", (update, origin, doc, transaction) => {
      if (origin === ORIGIN_REMOTE) return;
      this.dirty = true;
      const clock = transaction.afterState.get(doc.clientID);
      // A vector alone cannot confirm a delete-only transaction.
      this.pendingClock = clock === transaction.beforeState.get(doc.clientID) ? undefined : clock;
      const encoder = encoding.createEncoder();
      sync.writeUpdate(encoder, update);
      this.send(FrameKind.Sync, encoding.toUint8Array(encoder));
    });
    this.awareness.on("update", ({ added, updated, removed }: AwarenessUpdate, origin: unknown) => {
      if (origin === ORIGIN_REMOTE) return;
      const id = this.awareness.clientID;
      if (added.includes(id) || updated.includes(id) || removed.includes(id)) this.sendAwareness();
    });
  }

  onAck(fn: (stateVector: Uint8Array) => void): () => void {
    this.ackListeners.add(fn);
    return () => this.ackListeners.delete(fn);
  }

  onReplaced(fn: (next: LiveDocHandle) => void): () => void {
    this.replacementListeners.add(fn);
    return () => this.replacementListeners.delete(fn);
  }

  close(): void {
    this.session.release(this);
  }

  destroy(): void {
    this.failSync("Live document closed");
    this.ackListeners.clear();
    // Awareness registers its destroy callback on the doc's destroy event.
    this.ydoc.destroy();
    this.channel = undefined;
  }

  failSync(reason: string): void {
    this.rejectSync(new Error(reason));
  }

  startSync({ incarnation, editable }: Opened): void {
    this.incarnation = incarnation;
    this.editable = editable;
    const encoder = encoding.createEncoder();
    sync.writeSyncStep1(encoder, this.ydoc);
    this.send(FrameKind.Sync, encoding.toUint8Array(encoder));
    if (this.awareness.getLocalState()) this.sendAwareness();
  }

  ack(stateVector: Uint8Array): void {
    this.confirmEdits(stateVector);
    // Callbacks can change subscriptions while handling this acknowledgement.
    for (const fn of Array.from(this.ackListeners)) fn(stateVector);
  }

  private confirmEdits(stateVector: Uint8Array): void {
    if (this.pendingClock === undefined) return;
    try {
      const clock = Y.decodeStateVector(stateVector).get(this.ydoc.clientID) ?? 0;
      if (clock < this.pendingClock) return;
      this.pendingClock = undefined;
      this.dirty = false;
      this.lastSyncedText = this.ytext.toString();
    } catch {
      // Invalid state vectors cannot confirm local changes.
    }
  }

  receive(kind: FrameKind, payload: Uint8Array): void {
    try {
      if (kind === FrameKind.DocAwareness) {
        applyAwarenessUpdate(this.awareness, payload, ORIGIN_REMOTE);
      } else if (kind === FrameKind.Sync) {
        this.receiveSync(payload);
      }
    } catch (error) {
      console.warn("Invalid live document frame", error);
    }
  }

  private receiveSync(payload: Uint8Array): void {
    const decoder = decoding.createDecoder(payload);
    const type = decoding.readVarUint(decoder);
    if (type === sync.messageYjsSyncStep1) {
      // A clean read-only replica has nothing to upload. A dirty replica still
      // needs the server to accept its changes or refuse them explicitly.
      if (this.editable || this.dirty) {
        const encoder = encoding.createEncoder();
        sync.readSyncStep1(decoder, encoder, this.ydoc);
        this.send(FrameKind.Sync, encoding.toUint8Array(encoder));
      }
    } else if (type === sync.messageYjsSyncStep2 || type === sync.messageYjsUpdate) {
      Y.applyUpdate(this.ydoc, decoding.readVarUint8Array(decoder), ORIGIN_REMOTE);
      if (type === sync.messageYjsSyncStep2) {
        this.receivedStep2 = true;
        this.resolveSync();
      }
      if (this.receivedStep2 && !this.dirty) this.lastSyncedText = this.ytext.toString();
    }
  }

  private send(kind: FrameKind, payload: Uint8Array): void {
    if (this.channel !== undefined) {
      this.session.socket.sendBinary(encodeFrame(kind, this.channel, payload));
    }
  }

  private sendAwareness(): void {
    this.send(
      FrameKind.DocAwareness,
      encodeAwarenessUpdate(this.awareness, [this.awareness.clientID]),
    );
  }
}
