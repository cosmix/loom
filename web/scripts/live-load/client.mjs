import * as decoding from "lib0/decoding";
import * as encoding from "lib0/encoding";
import * as sync from "y-protocols/sync";
import * as Y from "yjs";
import { decodeFrame, encodeFrame, FrameKind } from "../../src/plan/live/frames.ts";

const TIMEOUT_MS = 30_000;
const REMOTE = Symbol("remote");

async function waitFor(promise, failure, label) {
  let timer;
  const timeout = new Promise((_, reject) => {
    timer = setTimeout(() => reject(new Error(`Timed out ${label}`)), TIMEOUT_MS);
  });
  try {
    return await Promise.race([promise, failure, timeout]);
  } finally {
    clearTimeout(timer);
  }
}

/** The planner refuses a `/ws` upgrade without the browser cookie it issues over HTTP. */
async function browserCookie(url, cookie) {
  const response = await fetch(new URL("/api/me", url), {
    headers: { Cookie: cookie },
    signal: AbortSignal.timeout(TIMEOUT_MS),
  });
  const issued = response.headers
    .getSetCookie()
    .map((value) => value.split(";", 1)[0])
    .find((pair) => pair.startsWith("loom_plan_browser_"));
  if (response.ok && issued) return issued;
  throw new Error(`/api/me issued no browser cookie (status ${response.status})`);
}

/** Connect to the hosted planner through its identity proxy. Use under Bun. */
export async function connect({ url, origin, cookie }) {
  const endpoint = new URL("/ws", url);
  endpoint.protocol = endpoint.protocol === "https:" ? "wss:" : "ws:";
  const cookies = `${cookie}; ${await browserCookie(url, cookie)}`;
  const socket = new WebSocket(endpoint, { headers: { Origin: origin, Cookie: cookies } });
  socket.binaryType = "arraybuffer";
  const client = createClient(socket);
  const opened = new Promise((resolve) => socket.addEventListener("open", resolve, { once: true }));
  try {
    await waitFor(opened, client.failed, `connecting to ${endpoint}`);
    return client;
  } catch (error) {
    client.close();
    throw error;
  }
}

function listen(listeners, fn) {
  listeners.add(fn);
  return () => listeners.delete(fn);
}

function dispatch(data, json, binary) {
  if (typeof data === "string") {
    const message = JSON.parse(data);
    for (const fn of json) fn(message);
  } else {
    const bytes = new Uint8Array(data);
    for (const fn of binary) fn(bytes);
  }
}

function listenToSocket(socket, { receive, fail, isClosing }) {
  socket.addEventListener("error", (event) => {
    if (!isClosing()) fail(new Error(event.message || "Planner WebSocket error"));
  });
  socket.addEventListener("close", ({ code, reason }) => {
    if (!isClosing()) fail(new Error(`Planner WebSocket closed early (${code}) ${reason}`.trim()));
  });
  socket.addEventListener("message", ({ data }) => {
    if (isClosing()) return;
    try {
      receive(data);
    } catch (error) {
      fail(error);
    }
  });
}

function createClient(socket) {
  const json = new Set();
  const binary = new Set();
  const documents = new Map();
  const { promise: failed, reject: fail } = Promise.withResolvers();
  void failed.catch(() => {});
  let closing = false;

  function send(data) {
    if (socket.readyState !== WebSocket.OPEN) throw new Error("Planner WebSocket is closed");
    socket.send(data);
  }

  listenToSocket(socket, {
    receive: (data) => dispatch(data, json, binary),
    fail,
    isClosing: () => closing,
  });

  const client = {
    failed,
    sendJson: (message) => send(JSON.stringify(message)),
    sendBinary: send,
    onJson: (fn) => listen(json, fn),
    onBinary: (fn) => listen(binary, fn),
    openDoc(path) {
      if (!documents.has(path)) {
        const document = new LiveDocument(client, path, () => documents.delete(path));
        documents.set(path, document);
        document.ready = document.open();
      }
      return documents.get(path).ready;
    },
    close() {
      if (closing) return;
      closing = true;
      for (const document of documents.values()) document.dispose();
      socket.close();
    },
  };
  return client;
}

class LiveDocument {
  ydoc = new Y.Doc();
  ytext = this.ydoc.getText("text");
  handshake = Promise.withResolvers();
  disposed = false;

  constructor(client, path, forget) {
    this.client = client;
    this.path = path;
    this.forget = forget;
    this.offJson = client.onJson((message) => this.control(message));
    this.offBinary = client.onBinary((bytes) => this.receive(bytes));
    this.ydoc.on("update", (update, origin) => {
      if (origin !== REMOTE) this.send((encoder) => sync.writeUpdate(encoder, update));
    });
  }

  async open() {
    try {
      this.client.sendJson({ type: "live", command: "open", path: this.path });
      await waitFor(this.handshake.promise, this.client.failed, `syncing ${this.path}`);
      return this;
    } catch (error) {
      this.dispose();
      throw error;
    }
  }

  control(message) {
    if (message.type !== "live" || message.path !== this.path) return;
    if (message.event === "refused") {
      this.handshake.reject(new Error(`Open refused for ${this.path}: ${message.reason}`));
    } else if (message.event === "opened") {
      const { channel, incarnation, editable } = message;
      Object.assign(this, { channel, incarnation, editable });
      this.send((encoder) => sync.writeSyncStep1(encoder, this.ydoc));
    }
  }

  send(write) {
    const encoder = encoding.createEncoder();
    write(encoder);
    this.client.sendBinary(
      encodeFrame(FrameKind.Sync, this.channel, encoding.toUint8Array(encoder)),
    );
  }

  receive(bytes) {
    const frame = decodeFrame(bytes);
    if (frame?.kind !== FrameKind.Sync || frame.channel !== this.channel) return;
    const decoder = decoding.createDecoder(frame.payload);
    const type = decoding.readVarUint(decoder);
    if (type === sync.messageYjsSyncStep1) {
      // The server rejects uploads, even empty ones, from read-only replicas.
      if (this.editable) this.send((encoder) => sync.readSyncStep1(decoder, encoder, this.ydoc));
    } else if (type === sync.messageYjsSyncStep2 || type === sync.messageYjsUpdate) {
      Y.applyUpdate(this.ydoc, decoding.readVarUint8Array(decoder), REMOTE);
      if (type === sync.messageYjsSyncStep2) this.handshake.resolve();
    } else {
      throw new Error(`Unexpected Yjs sync message ${type} for ${this.path}`);
    }
  }

  close() {
    if (this.disposed) return;
    this.dispose();
    this.client.sendJson({ type: "live", command: "close", channel: this.channel });
  }

  dispose() {
    if (this.disposed) return;
    this.disposed = true;
    this.forget();
    this.handshake.reject(new Error(`Closed ${this.path} during sync`));
    this.offJson();
    this.offBinary();
    this.ydoc.destroy();
  }
}
