import { FrameKind, encodeFrame } from "./frames";

export const AnchorKind = { Document: 0, Concept: 1, Diff: 2 } as const;
export type AnchorKind = (typeof AnchorKind)[keyof typeof AnchorKind];
/**
 * The mouse beside the character at the anchor offset: from that character's top left, in
 * units of its height, so the point names the same text whatever width or zoom shows it.
 */
export type LinePoint = { x: number; y: number };
/**
 * With `at`, the mouse at `at` beside the character at `offset`; without it, a caret at
 * `offset`; a range from `offset` to `selectionEnd` under the one anchor (an editor cursor's).
 */
export type PointerPosition = {
  kind: AnchorKind;
  offset: number;
  selectionEnd?: number;
  at?: LinePoint;
};
export type PointerSample = PointerPosition & { key: string };
/** Where the mouse is: over or beside the character at `offset`. */
export type MouseSample = PointerSample & { at: LinePoint };
/** A text position: the offset under an anchor key. */
export type TextAnchor = { key: string; offset: number };
/**
 * Text selected from `start` to `end` in the sender's document order. The ends can lie under
 * different anchors, such as two sentences in concept mode; equal ends clear the selection.
 */
export type SelectionSample = { kind: AnchorKind; start: TextAnchor; end: TextAnchor };

type Position = { anchor: number; offset: number };
type MouseRecord = Position & { kind: AnchorKind; at: LinePoint };
type SelectionRecord = { kind: AnchorKind; start: Position; end: Position };
export type RelayedPointer =
  | ({ type: "pointer"; slot: number } & MouseRecord)
  | ({ type: "selection"; slot: number } & SelectionRecord)
  | { type: "left"; slot: number }
  | { type: "gone"; slot: number };

const MAX_PAYLOAD = 24;
const MAX_LOCAL_ANCHORS = 256;
const GONE = 3;
const LEFT = 4;
/** The tag bit that marks a selection record; a pointer record's tag is the bare anchor kind. */
const SELECTION = 0x10;
/** Line units travel as i16 hundredths: a fifth of a pixel on a 20px line, 327 lines away. */
const LINE_SCALE = 100;
/**
 * 8 Hz. Smooth motion comes from the receiver, which plays the samples back one interval late
 * along a curve through them, so a higher rate would only cost bandwidth.
 */
export const SAMPLE_INTERVAL_MS = 125;

const isKind = (value: number): value is AnchorKind =>
  value === AnchorKind.Document || value === AnchorKind.Concept || value === AnchorKind.Diff;

function lineUnits(lines: number): number {
  if (!Number.isFinite(lines)) throw new RangeError("Invalid pointer position");
  return Math.min(0x7fff, Math.max(-0x8000, Math.round(lines * LINE_SCALE)));
}

function appendLinePoint(bytes: number[], { x, y }: LinePoint): void {
  for (const units of [lineUnits(x), lineUnits(y)]) bytes.push(units & 255, (units >> 8) & 255);
}

function readLinePoint(bytes: Uint8Array, start: number): LinePoint {
  const view = new DataView(bytes.buffer, bytes.byteOffset + start, 4);
  return { x: view.getInt16(0, true) / LINE_SCALE, y: view.getInt16(2, true) / LINE_SCALE };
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

function appendPosition(bytes: number[], { anchor, offset }: Position): void {
  if (!Number.isInteger(anchor) || anchor < 0 || anchor > 0xffff) {
    throw new RangeError("Invalid pointer anchor");
  }
  bytes.push(anchor & 255, anchor >>> 8);
  appendVarint(bytes, offset);
}

/** `[anchor u16 LE, offset uvarint]` at `start`, and the index after it. */
function readPosition(bytes: Uint8Array, start: number): [Position, number] | null {
  if (start + 2 > bytes.length) return null;
  const offset = readVarint(bytes, start + 2);
  return (
    offset && [{ anchor: bytes[start] + bytes[start + 1] * 256, offset: offset[0] }, offset[1]]
  );
}

/** `[kind, anchor u16 LE, offset uvarint, x i16 LE, y i16 LE]`: the mouse beside a character. */
export function encodePointer(record: MouseRecord): Uint8Array {
  const bytes = [record.kind];
  appendPosition(bytes, record);
  appendLinePoint(bytes, record.at);
  return Uint8Array.from(bytes);
}
/**
 * `[0x10 | kind, start anchor u16 LE, start uvarint, end anchor u16 LE, end uvarint]`: the text
 * from one position to another, which may lie under another anchor.
 */
export function encodeSelection(record: SelectionRecord): Uint8Array {
  const bytes = [SELECTION | record.kind];
  appendPosition(bytes, record.start);
  appendPosition(bytes, record.end);
  return Uint8Array.from(bytes);
}
/** The mouse left the document: every viewer hides its marker and keeps its selection. */
export const encodeLeft = (): Uint8Array => Uint8Array.of(LEFT);
/** The pointer stops showing: every viewer hides it, selection included. */
export const encodeGone = (): Uint8Array => Uint8Array.of(GONE);

/** Decode the payload after the binary frame header. The relay prepends the sender's slot. */
export function decodeRelayedPointer(bytes: Uint8Array): RelayedPointer | null {
  const slot = bytes[0] + bytes[1] * 256;
  if (bytes.length === 3 && bytes[2] === GONE) return { type: "gone", slot };
  if (bytes.length === 3 && bytes[2] === LEFT) return { type: "left", slot };
  if (bytes.length < 6 || bytes.length > MAX_PAYLOAD + 2) return null;
  const tag = bytes[2];
  const kind = tag & ~SELECTION;
  const first = readPosition(bytes, 3);
  if (!isKind(kind) || !first) return null;
  const [start, next] = first;
  if (tag === kind) {
    return next + 4 === bytes.length
      ? { type: "pointer", slot, kind, ...start, at: readLinePoint(bytes, next) }
      : null;
  }
  const second = readPosition(bytes, next);
  return second?.[1] === bytes.length
    ? { type: "selection", slot, kind, start, end: second[0] }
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
  | { type: "selection"; sample: SelectionSample }
  | { type: "left" }
  | { type: "gone" };
type Update = { owner: symbol; feature: string; message: PointerMessage };

const sameAnchor = (a: TextAnchor, b: TextAnchor) => a.key === b.key && a.offset === b.offset;
/** Whether a selection selects nothing: the receiver clears what it held. */
export const emptySelection = ({ start, end }: SelectionSample) => sameAnchor(start, end);

function sameMessage(a: PointerMessage | undefined, b: PointerMessage): boolean {
  if (a?.type !== b.type) return false;
  if (a.type === "selection" && b.type === "selection") {
    const [x, y] = [a.sample, b.sample];
    return x.kind === y.kind && sameAnchor(x.start, y.start) && sameAnchor(x.end, y.end);
  }
  if (a.type !== "mouse" || b.type !== "mouse") return true;
  const [x, y] = [a.sample, b.sample];
  return x.kind === y.kind && sameAnchor(x, y) && x.at.x === y.at.x && x.at.y === y.at.y;
}

/** The anchor keys a message names, in the order its payload carries them. */
function keysOf(message: PointerMessage): string[] {
  if (message.type === "mouse") return [message.sample.key];
  if (message.type === "selection") return [message.sample.start.key, message.sample.end.key];
  return [];
}

function payloadOf(message: PointerMessage, ids: number[]): Uint8Array {
  if (message.type === "gone") return encodeGone();
  if (message.type === "left") return encodeLeft();
  if (message.type === "mouse") {
    const { kind, offset, at } = message.sample;
    return encodePointer({ kind, anchor: ids[0], offset, at });
  }
  const { kind, start, end } = message.sample;
  return encodeSelection({
    kind,
    start: { anchor: ids[0], offset: start.offset },
    end: { anchor: ids[1], offset: end.offset },
  });
}

type Anchors = ReturnType<typeof anchorTable>;

function anchorTable(register: Transport["register"]) {
  const ids = new Map<string, number>();
  const registered = new Set<number>();
  return {
    id(key: string) {
      let id = ids.get(key);
      if (id !== undefined) {
        // Most recently used last, so a selection's second anchor never reclaims its first.
        ids.delete(key);
        ids.set(key, id);
      } else {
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
  const ids: number[] = [];
  for (const key of keysOf(message)) {
    const id = anchors.id(key);
    if (id === undefined) return false;
    ids.push(id);
  }
  return transport.send(encodeFrame(FrameKind.Pointer, 0, payloadOf(message, ids)));
}

/** The empty range that withdraws `sent`, or undefined when `sent` is not a live selection. */
function withdrawal(sent: PointerMessage | undefined): PointerMessage | undefined {
  if (sent?.type !== "selection" || emptySelection(sent.sample)) return undefined;
  const { kind, start } = sent.sample;
  return { type: "selection", sample: { kind, start, end: start } };
}

type Lane = {
  pending?: Update;
  last?: Update;
  lastAt: number;
  timer?: ReturnType<typeof setTimeout>;
};

/** What a reconnect makes the server forget and viewers hide: a pointer or live selection. */
function shownBy(update: Update | undefined): Update | undefined {
  const message = update?.message;
  const live =
    message?.type === "mouse" || (message?.type === "selection" && !emptySelection(message.sample));
  return live ? update : undefined;
}

/** Sends the lane's pending message when sharing, the server and the interval allow it. */
function flushLane(lane: Lane, transport: Transport, anchors: Anchors) {
  clearTimeout(lane.timer);
  lane.timer = undefined;
  const { pending } = lane;
  if (!pending || !transport.canShare() || sameMessage(lane.last?.message, pending.message)) {
    lane.pending = undefined;
    return;
  }
  // Held, not dropped: the tab is not in this feature yet, so the server would discard the
  // anchor registration. `kick` retries once the server has accepted the tab's `here`.
  if (!transport.joined(pending.feature)) return;
  const now = performance.now();
  const remaining = lane.lastAt + SAMPLE_INTERVAL_MS - now;
  if (remaining > 0) {
    lane.timer = setTimeout(() => flushLane(lane, transport, anchors), Math.ceil(remaining));
    return;
  }
  if (transmit(transport, anchors, pending.message)) {
    lane.last = pending;
    lane.lastAt = now;
    lane.pending = undefined;
  }
}

/** Latest-wins slot with a leading send and a trailing send once the interval has passed. */
function messageLane(transport: Transport, anchors: Anchors) {
  const lane: Lane = { lastAt: -Infinity };
  const flush = () => flushLane(lane, transport, anchors);
  const cancel = () => {
    clearTimeout(lane.timer);
    lane.timer = undefined;
  };
  return {
    offer(update: Update) {
      lane.pending = update;
      if (lane.timer === undefined) flush();
    },
    kick() {
      if (lane.pending && lane.timer === undefined) flush();
    },
    /** Drop what `owner` had queued or sent; without an owner, drop everything. */
    clear(owner?: symbol) {
      if (owner === undefined || lane.last?.owner === owner) lane.last = undefined;
      if (owner !== undefined && lane.pending?.owner !== owner) return;
      lane.pending = undefined;
      cancel();
    },
    /** The server forgot this tab: offer again what it was showing, once its `here` is in. */
    resync() {
      lane.pending ??= shownBy(lane.last);
      lane.last = undefined;
      cancel();
      if (lane.pending) lane.timer = setTimeout(flush, 0);
    },
    last: () => lane.last,
  };
}

/**
 * Puts a selection on its lane. Every overlay on the page hears a selection change, so `null`
 * withdraws only a selection that `by.owner` sent, and clears only what that owner queued.
 */
function offerSelectionTo(
  lane: ReturnType<typeof messageLane>,
  by: { owner: symbol; feature: string },
  sample: SelectionSample | null,
) {
  if (sample) return lane.offer({ ...by, message: { type: "selection", sample } });
  const sent = lane.last();
  const message = sent?.owner === by.owner ? withdrawal(sent.message) : undefined;
  if (message) lane.offer({ ...by, message });
  else lane.clear(by.owner);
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
    /** A selection is its own range; `null` clears the one this owner sent before. */
    offerSelection(owner: symbol, feature: string, sample: SelectionSample | null) {
      enter(feature);
      offerSelectionTo(selection, { owner, feature }, sample);
    },
    /** The mouse left the document; viewers hide its marker and keep the selection. */
    left(owner: symbol, feature: string) {
      enter(feature);
      mouse.offer({ owner, feature, message: { type: "left" } });
    },
    /** The pointer stops showing (the tab was hidden); viewers hide it and its selection. */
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
