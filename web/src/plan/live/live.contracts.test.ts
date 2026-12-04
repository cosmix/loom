import { EditorView, runScopeHandlers } from "@codemirror/view";
import { createStore } from "jotai/vanilla";
import * as decoding from "lib0/decoding";
import * as encoding from "lib0/encoding";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import * as sync from "y-protocols/sync";
import * as Y from "yjs";

import hello from "@/plan/api/fixtures/hello.json";
import server from "@/plan/api/fixtures/server-info.json";
import { connectPlanSocket } from "@/plan/api/socket";
import { createSourceEditor } from "@/plan/editor/codemirror";
import { openLiveDoc, type LiveDocHandle } from "@/plan/live/provider";
import { connectionAtom } from "@/plan/state/atoms";

// Declared here: these contracts are frozen before the provider and its test kit exist.
// Frames follow common.md: byte 0 kind (0 sync, 1 awareness), bytes 1-2 the channel (u16 LE),
// then a y-protocols sync message or awareness update.

const PATH = "product/f/a.md";
const INCARNATION = "incarnation-1";

function encodeFrame(kind: number, channel: number, payload: Uint8Array): Uint8Array {
  const frame = new Uint8Array(3 + payload.length);
  frame[0] = kind;
  frame[1] = channel & 0xff;
  frame[2] = channel >> 8;
  frame.set(payload, 3);
  return frame;
}

function bytesOf(data: unknown): Uint8Array {
  if (data instanceof ArrayBuffer) return new Uint8Array(data.slice(0));
  if (ArrayBuffer.isView(data)) {
    return new Uint8Array(data.buffer.slice(data.byteOffset, data.byteOffset + data.byteLength));
  }
  throw new Error("the relay accepts ArrayBuffer and typed-array frames");
}

function changesText(doc: Y.Doc, update: Uint8Array): boolean {
  const probe = new Y.Doc();
  Y.applyUpdate(probe, Y.encodeStateAsUpdate(doc));
  const before = probe.getText("text").toString();
  Y.applyUpdate(probe, update);
  const changed = probe.getText("text").toString() !== before;
  probe.destroy();
  return changed;
}

type LiveCommand =
  | { type: "live"; command: "open"; path: string }
  | { type: "live"; command: "close"; channel: number };

/** The server side of the relay: one Y.Doc per path, channels per socket, y-sync fan-out. */
class ServerDouble {
  readonly sockets = new Set<RelaySocket>();
  refuseFrom: RelaySocket | null = null;
  private readonly docs = new Map<string, Y.Doc>();
  private nextChannel = 1;

  constructor(initial: string) {
    this.doc(PATH).getText("text").insert(0, initial);
  }

  text(path: string): string {
    return this.doc(path).getText("text").toString();
  }

  command(from: RelaySocket, message: { type?: string } & Partial<LiveCommand>): void {
    if (message.type !== "live") return;
    if (message.command === "open" && typeof message.path === "string") {
      const channel = this.nextChannel++;
      from.channels.set(channel, message.path);
      const opened = { path: message.path, channel, incarnation: INCARNATION, editable: true };
      from.deliverJson({ type: "live", event: "opened", ...opened });
    } else if (message.command === "close" && typeof message.channel === "number") {
      from.channels.delete(message.channel);
    }
  }

  binary(from: RelaySocket, frame: Uint8Array): void {
    if (frame.length < 3) return;
    const kind = frame[0];
    const channel = frame[1] | (frame[2] << 8);
    const path = from.channels.get(channel);
    if (path === undefined) return;
    const payload = frame.subarray(3);
    if (kind === 1) this.fanOut(from, path, 1, payload);
    if (kind === 0) this.sync(from, path, channel, payload);
  }

  private sync(from: RelaySocket, path: string, channel: number, payload: Uint8Array): void {
    const doc = this.doc(path);
    const decoder = decoding.createDecoder(payload);
    const type = decoding.readVarUint(decoder);
    if (type === sync.messageYjsSyncStep1) {
      const encoder = encoding.createEncoder();
      sync.writeSyncStep2(encoder, doc, decoding.readVarUint8Array(decoder));
      from.deliverBinary(encodeFrame(0, channel, encoding.toUint8Array(encoder)));
      return;
    }
    const update = decoding.readVarUint8Array(decoder);
    if (from === this.refuseFrom && changesText(doc, update)) {
      from.deliverJson({ type: "live", event: "edit_refused", channel, reason: "role" });
      return;
    }
    Y.applyUpdate(doc, update, from);
    const encoder = encoding.createEncoder();
    sync.writeUpdate(encoder, update);
    this.fanOut(from, path, 0, encoding.toUint8Array(encoder));
  }

  private fanOut(from: RelaySocket, path: string, kind: number, payload: Uint8Array): void {
    for (const socket of this.sockets) {
      if (socket === from) continue;
      for (const [channel, open] of socket.channels) {
        if (open === path) socket.deliverBinary(encodeFrame(kind, channel, payload));
      }
    }
  }

  private doc(path: string): Y.Doc {
    let doc = this.docs.get(path);
    if (!doc) {
      doc = new Y.Doc();
      this.docs.set(path, doc);
    }
    return doc;
  }
}

let relay: ServerDouble;

/** A WebSocket whose frames go through `relay`; every delivery is a separate macrotask. */
class RelaySocket {
  static instances: RelaySocket[] = [];
  onopen: (() => void) | null = null;
  onclose: (() => void) | null = null;
  onerror: (() => void) | null = null;
  onmessage: ((event: { data: unknown }) => void) | null = null;
  readyState = 0;
  binaryType: "blob" | "arraybuffer" = "blob";
  readonly channels = new Map<number, string>();
  readonly url: string;

  constructor(url: string) {
    this.url = url;
    RelaySocket.instances.push(this);
    relay.sockets.add(this);
    setTimeout(() => {
      this.readyState = 1;
      this.onopen?.();
      this.deliverJson(hello);
    }, 0);
  }

  send(data: unknown): void {
    if (this.readyState !== 1) return;
    if (typeof data === "string") {
      const message = JSON.parse(data) as { type?: string } & Partial<LiveCommand>;
      setTimeout(() => relay.command(this, message), 0);
      return;
    }
    const frame = bytesOf(data);
    setTimeout(() => relay.binary(this, frame), 0);
  }

  close(): void {
    this.readyState = 3;
    relay.sockets.delete(this);
  }

  deliverJson(message: unknown): void {
    setTimeout(() => {
      if (this.readyState === 1) this.onmessage?.({ data: JSON.stringify(message) });
    }, 0);
  }

  deliverBinary(frame: Uint8Array): void {
    const copy = frame.slice();
    setTimeout(() => {
      if (this.readyState !== 1) return;
      const data = this.binaryType === "arraybuffer" ? copy.buffer : new Blob([copy]);
      this.onmessage?.({ data });
    }, 0);
  }
}

const cleanups: (() => void)[] = [];

async function client() {
  const store = createStore();
  const first = RelaySocket.instances.length;
  const connection = connectPlanSocket(store, {
    WebSocketImpl: RelaySocket as unknown as typeof WebSocket,
  });
  cleanups.push(() => connection.dispose());
  await vi.waitFor(() => expect(store.get(connectionAtom).phase).toBe("open"));
  const socket = RelaySocket.instances.slice(first).find((s) => s.readyState === 1);
  if (!socket) throw new Error("no open relay socket for this client");
  return { store, socket };
}

function track(handle: LiveDocHandle): LiveDocHandle {
  cleanups.push(() => handle.close());
  return handle;
}

function editor(handle: LiveDocHandle): EditorView {
  const parent = document.createElement("div");
  document.body.append(parent);
  const created = createSourceEditor(parent, {
    doc: "",
    live: handle,
    mode: "source",
    onChange: () => {},
    onSave: () => {},
  });
  cleanups.push(() => {
    created.destroy();
    parent.remove();
  });
  const view = EditorView.findFromDOM(parent.querySelector<HTMLElement>(".cm-editor")!);
  if (!view) throw new Error("createSourceEditor built no EditorView");
  return view;
}

function typeAt(view: EditorView, at: number, text: string): void {
  view.dispatch({ changes: { from: at, insert: text }, userEvent: "input.type" });
}

// The person's own undo key: whatever the editor binds to Mod-z (Ctrl-z outside macOS).
function pressUndo(view: EditorView): boolean {
  const event = new KeyboardEvent("keydown", {
    key: "z",
    ctrlKey: true,
    bubbles: true,
    cancelable: true,
  });
  return runScopeHandlers(view, event, "editor");
}

beforeEach(() => {
  RelaySocket.instances = [];
  vi.stubGlobal(
    "fetch",
    vi.fn().mockImplementation(async () => new Response(JSON.stringify(server))),
  );
});

afterEach(() => {
  while (cleanups.length > 0) cleanups.pop()?.();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("live documents", () => {
  it("two editors see each other's typing", async () => {
    relay = new ServerDouble("");
    const a = await client();
    const b = await client();
    const first = track(openLiveDoc(a.store, PATH));
    const second = track(openLiveDoc(b.store, PATH));
    await Promise.all([first.synced, second.synced]);

    first.ytext.insert(0, "a");

    await vi.waitFor(() => expect(second.ytext.toString()).toBe("a"));
    expect(relay.text(PATH)).toBe("a");
  });

  it("undo reverts only the person's own edits", async () => {
    relay = new ServerDouble("");
    const a = await client();
    const b = await client();
    const handleA = track(openLiveDoc(a.store, PATH));
    const handleB = track(openLiveDoc(b.store, PATH));
    await Promise.all([handleA.synced, handleB.synced]);
    const viewA = editor(handleA);
    const viewB = editor(handleB);

    typeAt(viewA, 0, "mine");
    await vi.waitFor(() => expect(viewB.state.doc.toString()).toBe("mine"));
    typeAt(viewB, viewB.state.doc.length, "theirs");
    await vi.waitFor(() => expect(viewA.state.doc.toString()).toBe("minetheirs"));

    expect(pressUndo(viewA)).toBe(true);
    await vi.waitFor(() => {
      expect(viewA.state.doc.toString()).toBe("theirs");
      expect(viewB.state.doc.toString()).toBe("theirs");
      expect(relay.text(PATH)).toBe("theirs");
    });
  });

  it("a refused edit rebuilds the sender's document from the server", async () => {
    relay = new ServerDouble("server text");
    const a = await client();
    const b = await client();
    const refused = track(openLiveDoc(a.store, PATH));
    const other = track(openLiveDoc(b.store, PATH));
    await Promise.all([refused.synced, other.synced]);
    relay.refuseFrom = a.socket;
    let destroyed = false;
    refused.ydoc.on("destroy", () => {
      destroyed = true;
    });

    refused.ytext.insert(0, "X");

    await vi.waitFor(() => expect(destroyed).toBe(true));
    const rebuilt = track(openLiveDoc(a.store, PATH));
    expect(rebuilt).not.toBe(refused);
    expect(rebuilt.ydoc).not.toBe(refused.ydoc);
    await rebuilt.synced;
    await vi.waitFor(() => expect(rebuilt.ytext.toString()).toBe("server text"));
    expect(relay.text(PATH)).toBe("server text");
    expect(other.ytext.toString()).toBe("server text");
  });
});
