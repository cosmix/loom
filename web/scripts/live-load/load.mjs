import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import * as Y from "yjs";
import { decodeFrame, encodeFrame, FrameKind } from "../../src/plan/live/frames.ts";
import {
  AnchorKind,
  decodeRelayedPointer,
  encodePointer,
} from "../../src/plan/live/pointer-frames.ts";
import { connect } from "./client.mjs";

const FEATURE = "alpha";
const DOC = "product/alpha/section_01.md";
const ANCHOR = `doc:${DOC}`;
const POINTER_MS = 125;
const PRESENCE_REFRESH_TICKS = 30_000 / POINTER_MS;
const TOKEN = /\[load-\d+:\d+\]/g;
const STARTUP_MS = 30_000;
const DRAIN_MS = 3000;
const DISK_MS = 10_000;

function options(args) {
  const parsed = { people: 20, editors: 10, seconds: 120 };
  const seen = new Set();
  for (let index = 0; index < args.length; index += 2) {
    const flag = args[index];
    const key = flag.slice(2);
    const value = Number(args[index + 1]);
    if (!flag.startsWith("--") || !Object.hasOwn(parsed, key) || seen.has(key)) {
      throw new Error(`Unexpected option ${flag}`);
    }
    if (!Number.isSafeInteger(value) || value < 1) {
      throw new Error(`${flag} needs a positive integer`);
    }
    seen.add(key);
    parsed[key] = value;
  }
  if (parsed.people < 2)
    throw new Error("--people must be at least 2 to measure delivery to peers");
  if (parsed.editors > parsed.people) throw new Error("--editors cannot exceed --people");
  return parsed;
}

class Delivery {
  sent = new Map();
  pairs = new Map();

  constructor(samples, participants) {
    this.samples = samples;
    this.participants = participants;
  }

  send(key, sender) {
    this.sent.set(key, { sender, at: performance.now(), recipients: new Set() });
  }

  receive(key, receiver, now) {
    const message = this.sent.get(key);
    if (!message || message.sender === receiver || message.recipients.has(receiver)) return;
    message.recipients.add(receiver);
    this.samples.push(now - message.at);
    const receivers = this.pairs.get(message.sender) ?? new Set();
    receivers.add(receiver);
    this.pairs.set(message.sender, receivers);
  }

  expected() {
    return this.sent.size * (this.participants.length - 1);
  }

  missing() {
    for (const [key, { sender, recipients }] of this.sent) {
      const peer = this.participants.find(({ id }) => id !== sender && !recipients.has(id));
      if (peer) return `${key} never reached ${peer.id}`;
    }
  }

  counts() {
    return {
      sent: this.sent.size,
      expected_deliveries: this.expected(),
      received: this.samples.length,
    };
  }
}

async function waitUntil(check, timeout, signal) {
  const deadline = performance.now() + timeout;
  do {
    signal.throwIfAborted();
    if (await check()) return true;
    await sleep(25, undefined, { signal });
  } while (performance.now() < deadline);
  return false;
}

function here(participant) {
  participant.client.sendJson({
    type: "live_presence",
    command: "here",
    feature: FEATURE,
    location: { kind: "document", path: DOC, editing: participant.editing },
    hidden: false,
    input: true,
  });
}

function joinPresence(participant, pointers) {
  const { client, id } = participant;
  const anchors = new Map();
  client.onJson((message) => {
    if (message.type === "live" && message.event === "edit_refused") {
      throw new Error(`EditRefused on channel ${message.channel}: ${message.reason}`);
    }
    if (message.type !== "live_presence" || message.feature !== FEATURE) return;
    if (message.event === "presence_list") {
      participant.sharing = new Map(
        message.entries.filter((entry) => entry.sharing).map((entry) => [entry.slot, entry.person]),
      );
    } else if (message.event === "anchors") {
      for (const [slot, key] of message.anchors) anchors.set(slot, key);
    }
  });
  client.onBinary((bytes) => {
    const now = performance.now();
    const frame = decodeFrame(bytes);
    if (frame?.kind !== FrameKind.Pointer || frame.channel !== 0) return;
    const pointer = decodeRelayedPointer(frame.payload);
    if (!pointer || anchors.get(pointer.anchor) !== ANCHOR) return;
    const sender = participant.sharing.get(pointer.slot);
    if (sender) pointers.receive(`${sender}:${pointer.offset}`, id, now);
  });
  here(participant);
  client.sendJson({ type: "live_presence", command: "share_pointer", on: true });
  client.sendJson({ type: "live_presence", command: "anchor", id: 1, key: ANCHOR });
}

async function openDoc(participant, edits) {
  const { id, client, editing } = participant;
  const doc = await client.openDoc(DOC);
  if (editing && !doc.editable) throw new Error(`${id} opened ${DOC} without edit permission`);
  participant.doc = doc;
  doc.ytext.observe((event, transaction) => {
    if (transaction.local) return;
    const now = performance.now();
    for (const { insert } of event.delta) {
      if (typeof insert !== "string") continue;
      for (const [token] of insert.matchAll(TOKEN)) edits.receive(token, id, now);
    }
  });
}

function sendPointer(participant, pointers, sequence) {
  // The offset carries the sequence the receivers time; the box point is fixed.
  const at = { x: 0.5, y: 0.5 };
  const payload = encodePointer({ kind: AnchorKind.Document, anchor: 1, offset: sequence, at });
  const frame = encodeFrame(FrameKind.Pointer, 0, payload);
  pointers.send(`${participant.id}:${sequence}`, participant.id);
  participant.client.sendBinary(frame);
}

function sendEdit(participant, edits, sequence) {
  const { doc, id } = participant;
  const token = `[${id}:${sequence}]`;
  edits.send(token, id);
  doc.ytext.insert(doc.ytext.length, `\n${token}`);
}

async function drive(participant, traffic, timing, signal) {
  const { start, end, phase } = timing;
  let next = start + phase;
  let sequence = 0;
  while (next < end) {
    await sleep(Math.max(0, next - performance.now()), undefined, { signal });
    const now = performance.now();
    if (now >= end) break;
    sequence++;
    if (sequence % PRESENCE_REFRESH_TICKS === 0) here(participant);
    sendPointer(participant, traffic.pointers, sequence);
    if (participant.editing && sequence % 2 === 1) sendEdit(participant, traffic.edits, sequence);
    // Keep each sender at 8 Hz and avoid bursts if the event loop was delayed.
    next = Math.max(next + POINTER_MS, now + POINTER_MS);
  }
  if (sequence === 0) throw new Error(`${participant.id} sent no traffic`);
}

async function drain(traffic, signal) {
  const { edits, pointers } = traffic;
  const drained = () =>
    edits.samples.length === edits.expected() && pointers.samples.length === pointers.expected();
  await waitUntil(drained, DRAIN_MS, signal);
  const missingEdit = edits.missing();
  if (missingEdit) throw new Error(`Missing edit: ${missingEdit}`);
  // Pointers are best effort. Check that each path worked and report its aggregate drops.
  for (const { id } of pointers.participants) {
    const peers = pointers.pairs.get(id);
    const missingPeer = pointers.participants.find(
      (peer) => peer.id !== id && !peers?.has(peer.id),
    );
    if (missingPeer) throw new Error(`No pointers from ${id} reached ${missingPeer.id}`);
  }
}

/**
 * The largest encoded document state a protocol client holds, in bytes. It is the client
 * replica's encoding (Y.encodeStateAsUpdate), which tracks but need not equal the server's.
 */
function largestState(participants) {
  return Math.max(
    0,
    ...participants.map(({ doc }) => (doc ? Y.encodeStateAsUpdate(doc.ydoc).byteLength : 0)),
  );
}

async function verifyText(h, participants, signal) {
  const text = participants[0].doc.ytext.toString();
  const file = join(h.repo, "doc", DOC);
  const matches = async () => (await readFile(file, "utf8")) === text;
  if (!(await waitUntil(matches, DISK_MS, signal))) {
    throw new Error(`Saved file did not match the live text within ${DISK_MS} ms: ${file}`);
  }
  for (const { id, doc } of participants) {
    if (doc.ytext.toString() !== text) throw new Error(`${id}'s text differs from the saved file`);
  }
}

async function exercise(h, participants, traffic, { seconds, details }, signal) {
  for (const participant of participants) joinPresence(participant, traffic.pointers);
  await Promise.all(participants.map((participant) => openDoc(participant, traffic.edits)));
  const present = () =>
    participants.every(({ sharing }) => {
      const people = new Set(sharing.values());
      return participants.every(({ id }) => people.has(id));
    });
  if (!(await waitUntil(present, STARTUP_MS, signal))) {
    throw new Error("Not every participant joined alpha and shared its pointer");
  }
  const start = performance.now();
  const end = start + seconds * 1000;
  try {
    await Promise.all(
      participants.map((participant, index) => {
        const phase = (index * POINTER_MS) / participants.length;
        return drive(participant, traffic, { start, end, phase }, signal);
      }),
    );
    await drain(traffic, signal);
    await verifyText(h, participants, signal);
  } finally {
    // Every edit appends, so the state only grows and the last sample is the largest.
    details.largest_encoded_state_bytes = largestState(participants);
  }
}

async function connectParticipants(h, participants) {
  const results = await Promise.allSettled(
    participants.map(async (participant) => {
      const { id } = participant;
      const { origin } = h;
      try {
        participant.client = await connect({ url: origin, origin, cookie: h.cookieFor(id) });
      } catch (error) {
        throw new Error(`${id} never connected: ${error.message}`, { cause: error });
      }
    }),
  );
  const failed = results.find((result) => result.status === "rejected");
  if (failed) throw failed.reason;
}

export async function runLoad({ h, args, signal, measurements, details }) {
  const { people, editors, seconds } = options(args);
  Object.assign(details, { people, editors, seconds });
  const participants = Array.from({ length: people }, (_, index) => ({
    id: `load-${index + 1}`,
    editing: index < editors,
    sharing: new Map(),
  }));
  measurements.edits = { samples: [], threshold_ms: 200 };
  measurements.pointers = { samples: [], threshold_ms: 200 };
  const traffic = {
    edits: new Delivery(measurements.edits.samples, participants),
    pointers: new Delivery(measurements.pointers.samples, participants),
  };
  const done = new AbortController();
  const active = AbortSignal.any([signal, done.signal]);
  try {
    for (const { id, editing } of participants) {
      active.throwIfAborted();
      if (editing) await h.grant(FEATURE, id, "editor");
    }
    await connectParticipants(h, participants);
    active.throwIfAborted();
    const failures = participants.map(({ client, id }) =>
      client.failed.catch((error) => {
        throw new Error(`${id}: ${error.message}`, { cause: error });
      }),
    );
    await Promise.race([
      exercise(h, participants, traffic, { seconds, details }, active),
      ...failures,
    ]);
  } finally {
    done.abort();
    for (const { client } of participants) client?.close();
    details.delivery = { edits: traffic.edits.counts(), pointers: traffic.pointers.counts() };
  }
}
