import { FrameKind, encodeFrame } from "./frames";

export const AnchorKind = { Document: 0, Concept: 1, Diff: 2 } as const;
export type AnchorKind = (typeof AnchorKind)[keyof typeof AnchorKind];
export type PointerPosition = { kind: AnchorKind; offset: number; selectionEnd?: number };
export type PointerSample = PointerPosition & { key: string };

type PointerRecord = PointerPosition & { anchor: number };
type RelayedPointer = PointerRecord & { slot: number };

const MAX_PAYLOAD = 24;
const MAX_LOCAL_ANCHORS = 256;
const INTERVAL = 125;

function appendVarint(bytes: number[], value: number): void {
  if (!Number.isSafeInteger(value) || value < 0) throw new RangeError("Invalid pointer offset");
  while (value >= 128) {
    bytes.push((value % 128) + 128);
    value = Math.floor(value / 128);
  }
  bytes.push(value);
}

function readVarint(bytes: Uint8Array, start: number): [number, number] | null {
  let value = 0;
  let scale = 1;
  for (let i = start; i < bytes.length && i < start + 8; i++) {
    const byte = bytes[i];
    value += (byte & 127) * scale;
    if (!Number.isSafeInteger(value)) return null;
    if (byte < 128) return i === start || byte !== 0 ? [value, i + 1] : null;
    scale *= 128;
  }
  return null;
}

export function encodePointer({ kind, anchor, offset, selectionEnd }: PointerRecord): Uint8Array {
  if (!Number.isInteger(anchor) || anchor < 0 || anchor > 0xffff) {
    throw new RangeError("Invalid pointer anchor");
  }
  const bytes = [kind, anchor & 255, anchor >>> 8];
  appendVarint(bytes, offset);
  if (selectionEnd !== undefined) appendVarint(bytes, selectionEnd);
  return Uint8Array.from(bytes);
}

/** Decode the payload after the binary frame header. The relay prepends the sender's slot. */
export function decodeRelayedPointer(bytes: Uint8Array): RelayedPointer | null {
  if (bytes.length < 6 || bytes.length > MAX_PAYLOAD + 2) return null;
  const kind = bytes[2];
  if (kind !== AnchorKind.Document && kind !== AnchorKind.Concept && kind !== AnchorKind.Diff) {
    return null;
  }
  const position = readVarint(bytes, 5);
  if (!position) return null;
  const [offset, next] = position;
  const record = {
    kind,
    slot: bytes[0] + bytes[1] * 256,
    anchor: bytes[3] + bytes[4] * 256,
    offset,
  };
  if (next === bytes.length) return record;
  const end = readVarint(bytes, next);
  return end?.[1] === bytes.length ? { ...record, selectionEnd: end[0] } : null;
}

type Transport = {
  canShare: () => boolean;
  register: (id: number, key: string) => boolean;
  send: (frame: Uint8Array) => boolean;
};
type Update = { owner: symbol; feature: string; sample: PointerSample };

function sameSample(a: Update | undefined, b: Update): boolean {
  return (
    a?.owner === b.owner &&
    a.feature === b.feature &&
    a.sample.key === b.sample.key &&
    a.sample.kind === b.sample.kind &&
    a.sample.offset === b.sample.offset &&
    a.sample.selectionEnd === b.sample.selectionEnd
  );
}

function anchorTable(register: Transport["register"]) {
  const ids = new Map<string, number>();
  const registered = new Set<number>();
  return {
    id(key: string) {
      let id = ids.get(key);
      if (id === undefined) {
        id = ids.size + 1;
        if (id > MAX_LOCAL_ANCHORS) {
          // The server caps each tab's table. It accepts a new registration for an existing id.
          const [oldKey, oldId] = ids.entries().next().value!;
          ids.delete(oldKey);
          registered.delete(oldId);
          id = oldId;
        }
        ids.set(key, id);
      }
      if (!registered.has(id)) {
        if (!register(id, key)) return;
        registered.add(id);
      }
      return id;
    },
    reset: () => registered.clear(),
  };
}

function pointerQueue(transport: Transport, anchors: ReturnType<typeof anchorTable>) {
  let pending: Update | undefined;
  let last: Update | undefined;
  let lastAt = -Infinity;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const cancel = () => {
    clearTimeout(timer);
    timer = undefined;
  };

  function flush() {
    cancel();
    if (!pending || !transport.canShare() || sameSample(last, pending)) {
      pending = undefined;
      return;
    }
    const now = performance.now();
    const remaining = lastAt + INTERVAL - now;
    if (remaining > 0) {
      timer = setTimeout(flush, Math.ceil(remaining));
      return;
    }
    const { sample } = pending;
    const anchor = anchors.id(sample.key);
    if (
      anchor !== undefined &&
      transport.send(encodeFrame(FrameKind.Pointer, 0, encodePointer({ ...sample, anchor })))
    ) {
      last = pending;
      lastAt = now;
      pending = undefined;
    }
  }

  return {
    offer(update: Update) {
      pending = update;
      if (timer === undefined) flush();
    },
    clear(owner?: symbol) {
      if (owner === undefined || last?.owner === owner) last = undefined;
      if (owner !== undefined && pending?.owner !== owner) return;
      pending = undefined;
      cancel();
    },
    resync() {
      last = undefined;
      cancel();
      // Let the presence sender publish its new "here" before retrying an unsent sample.
      if (pending) timer = setTimeout(flush, 0);
    },
  };
}

/** One trailing sample and one sender-local anchor table for the tab's socket. */
export function createPointerSender(transport: Transport) {
  const anchors = anchorTable(transport.register);
  const queue = pointerQueue(transport, anchors);
  let currentFeature: string | undefined;
  return {
    offer(owner: symbol, feature: string, sample: PointerSample) {
      if (feature !== currentFeature) {
        currentFeature = feature;
        anchors.reset();
      }
      queue.offer({ owner, feature, sample });
    },
    clear: queue.clear,
    resync() {
      anchors.reset();
      queue.resync();
    },
  };
}
