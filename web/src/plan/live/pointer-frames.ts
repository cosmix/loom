import { FrameKind, encodeFrame } from "./frames";

export const AnchorKind = { Document: 0, Concept: 1, Diff: 2 } as const;
export type AnchorKind = (typeof AnchorKind)[keyof typeof AnchorKind];
/**
 * A point inside the box of the block whose text starts at the anchor offset, as fractions of
 * the box's width and height; values outside 0..1 lie beside the box.
 */
export type BoxPoint = { x: number; y: number };
/**
 * With `at`, the mouse at `at` in the block starting at `offset`; without it, a caret at
 * `offset`; a selection from `offset` to `selectionEnd` (equal ends clear it).
 */
export type PointerPosition = {
  kind: AnchorKind;
  offset: number;
  selectionEnd?: number;
  at?: BoxPoint;
};
export type PointerSample = PointerPosition & { key: string };
/** Where the mouse is: inside or beside the block whose text starts at `offset`. */
export type MouseSample = PointerSample & { at: BoxPoint };

type Anchored = { kind: AnchorKind; anchor: number };
type MouseRecord = Anchored & { offset: number; at: BoxPoint };
type SelectionRecord = Anchored & { start: number; end: number };
export type RelayedPointer =
  | ({ type: "pointer"; slot: number } & MouseRecord)
  | ({ type: "selection"; slot: number } & SelectionRecord)
  | { type: "gone"; slot: number };

const MAX_PAYLOAD = 24;
const MAX_LOCAL_ANCHORS = 256;
const GONE = 3;
/** The tag bit that marks a selection record; a pointer record's tag is the bare anchor kind. */
const SELECTION = 0x10;
/** Box fractions travel as i16 thousandths: three decimals, up to 32 boxes beside the anchor. */
const BOX_SCALE = 1000;
/**
 * 8 Hz. Smooth motion comes from the receiver, which plays the samples back one interval late
 * along a curve through them, so a higher rate would only cost bandwidth.
 */
export const SAMPLE_INTERVAL_MS = 125;

const isKind = (value: number): value is AnchorKind =>
  value === AnchorKind.Document || value === AnchorKind.Concept || value === AnchorKind.Diff;

function boxUnits(fraction: number): number {
  if (!Number.isFinite(fraction)) throw new RangeError("Invalid pointer position");
  return Math.min(0x7fff, Math.max(-0x8000, Math.round(fraction * BOX_SCALE)));
}

function appendBoxPoint(bytes: number[], { x, y }: BoxPoint): void {
  for (const units of [boxUnits(x), boxUnits(y)]) bytes.push(units & 255, (units >> 8) & 255);
}

function readBoxPoint(bytes: Uint8Array, start: number): BoxPoint {
  const view = new DataView(bytes.buffer, bytes.byteOffset + start, 4);
  return { x: view.getInt16(0, true) / BOX_SCALE, y: view.getInt16(2, true) / BOX_SCALE };
}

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

function anchored(tag: number, anchor: number, ...offsets: number[]): number[] {
  if (!Number.isInteger(anchor) || anchor < 0 || anchor > 0xffff) {
    throw new RangeError("Invalid pointer anchor");
  }
  const bytes = [tag, anchor & 255, anchor >>> 8];
  for (const offset of offsets) appendVarint(bytes, offset);
  return bytes;
}

/** `[kind, anchor u16 LE, block offset uvarint, x i16 LE, y i16 LE]`: the mouse in a block. */
export function encodePointer(record: MouseRecord): Uint8Array {
  const bytes = anchored(record.kind, record.anchor, record.offset);
  appendBoxPoint(bytes, record.at);
  return Uint8Array.from(bytes);
}
/** `[0x10 | kind, anchor u16 LE, start uvarint, end uvarint]`: a text range. */
export const encodeSelection = (record: SelectionRecord): Uint8Array =>
  Uint8Array.from(anchored(SELECTION | record.kind, record.anchor, record.start, record.end));
/** The pointer left the document: every viewer hides it, selection included. */
export const encodeGone = (): Uint8Array => Uint8Array.of(GONE);

/** Decode the payload after the binary frame header. The relay prepends the sender's slot. */
export function decodeRelayedPointer(bytes: Uint8Array): RelayedPointer | null {
  const slot = bytes[0] + bytes[1] * 256;
  if (bytes.length === 3 && bytes[2] === GONE) return { type: "gone", slot };
  if (bytes.length < 6 || bytes.length > MAX_PAYLOAD + 2) return null;
  const tag = bytes[2];
  const kind = tag & ~SELECTION;
  const first = readVarint(bytes, 5);
  if (!isKind(kind) || !first) return null;
  const record = { kind, slot, anchor: bytes[3] + bytes[4] * 256 };
  if (tag === kind) {
    return first[1] + 4 === bytes.length
      ? { type: "pointer", ...record, offset: first[0], at: readBoxPoint(bytes, first[1]) }
      : null;
  }
  const second = readVarint(bytes, first[1]);
  return second?.[1] === bytes.length
    ? { type: "selection", ...record, start: first[0], end: second[0] }
    : null;
}

type Transport = {
  canShare: () => boolean;
  /** Whether the server holds this tab in `feature`; registrations sent earlier are dropped. */
  joined: (feature: string) => boolean;
  register: (id: number, key: string) => boolean;
  send: (frame: Uint8Array) => boolean;
};
export type PointerMessage =
  | { type: "mouse"; sample: MouseSample }
  | { type: "selection"; sample: PointerSample }
  | { type: "gone" };
type Update = { owner: symbol; feature: string; message: PointerMessage };

function sameMessage(a: PointerMessage | undefined, b: PointerMessage): boolean {
  if (a?.type !== b.type) return false;
  if (a.type === "gone" || b.type === "gone") return true;
  return (
    a.sample.key === b.sample.key &&
    a.sample.kind === b.sample.kind &&
    a.sample.offset === b.sample.offset &&
    a.sample.selectionEnd === b.sample.selectionEnd &&
    a.sample.at?.x === b.sample.at?.x &&
    a.sample.at?.y === b.sample.at?.y
  );
}

function payloadOf(message: PointerMessage, anchor: number): Uint8Array {
  if (message.type === "gone") return encodeGone();
  if (message.type === "mouse") {
    const { kind, offset, at } = message.sample;
    return encodePointer({ kind, anchor, offset, at });
  }
  const { kind, offset, selectionEnd } = message.sample;
  return encodeSelection({ kind, anchor, start: offset, end: selectionEnd ?? offset });
}

type Anchors = ReturnType<typeof anchorTable>;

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

function transmit(transport: Transport, anchors: Anchors, message: PointerMessage): boolean {
  const anchor = message.type === "gone" ? 0 : anchors.id(message.sample.key);
  return (
    anchor !== undefined &&
    transport.send(encodeFrame(FrameKind.Pointer, 0, payloadOf(message, anchor)))
  );
}

/** The empty range that withdraws `sent`, or undefined when `sent` is not a live selection. */
function withdrawal(sent: PointerMessage | undefined): PointerMessage | undefined {
  if (sent?.type !== "selection" || sent.sample.selectionEnd === sent.sample.offset) {
    return undefined;
  }
  return { type: "selection", sample: { ...sent.sample, selectionEnd: sent.sample.offset } };
}

/** Latest-wins slot with a leading send and a trailing send once the interval has passed. */
function messageLane(transport: Transport, anchors: Anchors) {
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
    if (!pending || !transport.canShare() || sameMessage(last?.message, pending.message)) {
      pending = undefined;
      return;
    }
    // Held, not dropped: the tab is not in this feature yet, so the server would discard the
    // anchor registration. `kick` retries once the server has accepted the tab's `here`.
    if (!transport.joined(pending.feature)) return;
    const now = performance.now();
    const remaining = lastAt + SAMPLE_INTERVAL_MS - now;
    if (remaining > 0) {
      timer = setTimeout(flush, Math.ceil(remaining));
      return;
    }
    if (transmit(transport, anchors, pending.message)) {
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
    kick() {
      if (pending && timer === undefined) flush();
    },
    /** Drop what `owner` had queued or sent; without an owner, drop everything. */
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
    last: () => last,
  };
}

/**
 * One sender-local anchor table for the tab's socket, with a lane for the pointer and one for
 * the selection so a moving pointer never starves or replaces the selection.
 */
export function createPointerSender(transport: Transport) {
  const anchors = anchorTable(transport.register);
  const mouse = messageLane(transport, anchors);
  const selection = messageLane(transport, anchors);
  let currentFeature: string | undefined;
  const enter = (feature: string) => {
    if (feature === currentFeature) return;
    currentFeature = feature;
    anchors.reset();
  };
  return {
    offer(owner: symbol, feature: string, sample: MouseSample) {
      enter(feature);
      mouse.offer({ owner, feature, message: { type: "mouse", sample } });
    },
    /** A selection is its own range; `null` clears the one sent before. */
    offerSelection(owner: symbol, feature: string, sample: PointerSample | null) {
      enter(feature);
      const message: PointerMessage | undefined = sample
        ? { type: "selection", sample }
        : withdrawal(selection.last()?.message);
      if (message) selection.offer({ owner, feature, message });
      else selection.clear();
    },
    /** The pointer left the document; viewers hide it and its selection at once. */
    gone(owner: symbol, feature: string) {
      enter(feature);
      selection.clear();
      mouse.offer({ owner, feature, message: { type: "gone" } });
    },
    kick() {
      mouse.kick();
      selection.kick();
    },
    clear(owner?: symbol) {
      mouse.clear(owner);
      selection.clear(owner);
    },
    resync() {
      anchors.reset();
      mouse.resync();
      selection.resync();
    },
  };
}
