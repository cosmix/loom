import { randomUUID } from "node:crypto";
import { writeFile } from "node:fs/promises";
import { join } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import { runHosted } from "./hosted-run.mjs";
import { verdict } from "./stats.mjs";

const FEATURE = "alpha";
const OWNER = "room-load-owner";
const POST_DEADLINE_MS = 2000;
const THRESHOLD_MS = 400;

function integerOption(value, name, minimum) {
  const number = Number(value);
  if (!/^\d+$/.test(value) || !Number.isSafeInteger(number) || number < minimum) {
    throw new Error(`--${name} must be an integer of at least ${minimum}`);
  }
  return number;
}

export function parseRoomArgs(args) {
  const { values } = parseArgs({
    args,
    options: {
      people: { type: "string", default: "20" },
      seconds: { type: "string", default: "120" },
    },
  });
  return {
    people: integerOption(values.people, "people", 2),
    seconds: integerOption(values.seconds, "seconds", 1),
  };
}

export class RoomDeliveries {
  pending = new Map();
  samples = [];
  late = [];
  expected = 0;
  lastDeadline = 0;

  send(message, sender, people, at) {
    const recipients = new Set(people.filter((person) => person !== sender));
    const deadline = at + POST_DEADLINE_MS;
    this.pending.set(message, { sender, recipients, at, deadline });
    this.expected += recipients.size;
    this.lastDeadline = deadline;
  }

  receive(message, sender, recipient, at) {
    const post = this.pending.get(message);
    if (!post || post.sender !== sender || !post.recipients.delete(recipient)) return;
    this.samples.push(at - post.at);
    if (at > post.deadline) this.late.push({ message, recipient });
    if (!post.recipients.size) this.pending.delete(message);
  }

  result() {
    const missing = [...this.late];
    for (const [message, { recipients }] of this.pending) {
      for (const recipient of recipients) missing.push({ message, recipient });
    }
    const measurement = { samples: this.samples, threshold_ms: THRESHOLD_MS };
    const { p95, pass } = verdict(measurement);
    return {
      ...measurement,
      p95,
      expected: this.expected,
      deadline_ms: POST_DEADLINE_MS,
      missing,
      pass: pass && missing.length === 0,
    };
  }
}

function isRoomFrame(frame) {
  return frame.type === "chat" && frame.frame === "room";
}

export async function roomRequest(client, command, match, signal) {
  const { promise, resolve, reject } = Promise.withResolvers();
  const deadline = AbortSignal.any([signal, AbortSignal.timeout(10_000)]);
  const abort = () => reject(new Error(`Waiting for room ${command.command}: ${deadline.reason}`));
  const off = client.onJson((frame) => {
    const sameCommand = command.client_id !== undefined && frame.client_id === command.client_id;
    if (frame.type === "chat" && frame.frame === "result" && sameCommand && !frame.ok) {
      reject(new Error(`Room ${command.command} refused: ${frame.error}`));
    }
    if (!isRoomFrame(frame)) return;
    if (frame.room === "not_sent" && sameCommand) {
      reject(new Error(`Room post refused: ${frame.reason}`));
    } else if (match(frame)) resolve(frame);
  });
  deadline.addEventListener("abort", abort, { once: true });
  try {
    deadline.throwIfAborted();
    client.sendJson({ type: "chat", ...command });
    return await Promise.race([promise, client.failed]);
  } finally {
    deadline.removeEventListener("abort", abort);
    off();
  }
}

/**
 * The command has no addressing flag: the room reads the words. The load texts open with
 * `@everyone`, and a text that names someone other than Claude is talk between people, so no
 * post here starts a turn.
 */
function postCommand({ chat, text }) {
  return {
    type: "chat",
    command: "post",
    chat,
    feature: FEATURE,
    client_id: randomUUID(),
    text,
    attachments: [],
  };
}

export function postRoom(client, post, signal) {
  const command = postCommand(post);
  return roomRequest(
    client,
    command,
    (frame) => frame.room === "accepted" && frame.client_id === command.client_id,
    signal,
  );
}

export function openRoom(client, chat, signal) {
  return roomRequest(
    client,
    { command: "open", chat },
    (frame) => frame.room === "snapshot" && frame.chat.id === chat,
    signal,
  );
}

export async function waitForRoom(client, chat, signal, check, description) {
  try {
    for (;;) {
      const snapshot = await openRoom(client, chat, signal);
      if (check(snapshot)) return snapshot;
      await delay(250, undefined, { signal });
    }
  } catch (error) {
    throw new Error(`Waiting for ${description}: ${error}`, { cause: error });
  }
}

export async function waitForRoomPlanner(h, signal) {
  const deadline = AbortSignal.any([signal, AbortSignal.timeout(30_000)]);
  for (;;) {
    const response = await fetch(new URL("/readyz", h.origin), { signal: deadline });
    const body = await response.text();
    if (response.ok) return;
    if (response.status !== 503 || body !== "not ready") {
      throw new Error(`GET /readyz returned HTTP ${response.status}: ${body}`);
    }
    await delay(250, undefined, { signal: deadline });
  }
}

async function connectPeople(h, people, clients, signal) {
  const { connect } = await import("./client.mjs");
  const url = h.url;
  for (const [index, person] of people.entries()) {
    const response = await h.fetchAs(person, "/api/me", { signal });
    if (!response.ok) throw new Error(`Sign-in for ${person} returned HTTP ${response.status}`);
    await response.body?.cancel();
    await h.grant(FEATURE, person, index === 0 ? "editor" : "commenter");
    signal.throwIfAborted();
    clients.push(await connect({ url, origin: h.origin, cookie: h.cookieFor(person) }));
  }
}

function observe(client, chat, recipient, deliveries) {
  return client.onJson((frame) => {
    const at = performance.now();
    if (isRoomFrame(frame) && frame.room === "message" && frame.chat === chat) {
      deliveries.receive(frame.text, frame.author.id, recipient, at);
    }
  });
}

function interval() {
  return 2000 + Math.random() * 8000;
}

async function sendPosts({ clients, people, chat, seconds, deliveries, signal }) {
  const start = performance.now();
  const end = start + seconds * 1000;
  const due = people.map(() => start + interval());
  let sequence = 0;
  for (;;) {
    const next = Math.min(...due);
    await delay(Math.max(0, Math.ceil(Math.min(next, end) - performance.now())), undefined, {
      signal,
    });
    if (next >= end || performance.now() >= end) break;
    const index = due.indexOf(next);
    const person = people[index];
    const text = `@everyone Room load message ${++sequence} from ${person}`;
    const command = postCommand({ chat, text });
    const at = performance.now();
    clients[index].sendJson(command);
    deliveries.send(text, person, people, at);
    due[index] = at + interval();
  }
  // Keep listening through the last post's full deadline.
  await delay(Math.max(0, Math.ceil(deliveries.lastDeadline - performance.now())), undefined, {
    signal,
  });
}

async function prepareRoom(clients, signal) {
  const [editor] = clients;
  // An opening that names people starts an idle chat, so there is no turn to wait for.
  const { chat } = await postRoom(
    editor,
    { chat: null, text: "@everyone Room load setup" },
    signal,
  );
  await Promise.all(clients.slice(1).map((client) => openRoom(client, chat, signal)));
  return chat;
}

async function measureRoom(h, { people: count, seconds }, deliveries, signal) {
  const people = Array.from({ length: count }, (_, index) => `room-load-${index + 1}`);
  const clients = [];
  const unsubscribe = [];
  const done = new AbortController();
  const active = AbortSignal.any([signal, done.signal]);
  try {
    await waitForRoomPlanner(h, active);
    await connectPeople(h, people, clients, active);
    const chat = await prepareRoom(clients, active);
    for (const [index, client] of clients.entries()) {
      unsubscribe.push(observe(client, chat, people[index], deliveries));
    }
    await Promise.race([
      sendPosts({ clients, people, chat, seconds, deliveries, signal: active }),
      ...clients.map((client) => client.failed),
    ]);
  } finally {
    done.abort();
    for (const off of unsubscribe) off();
    for (const client of clients) client.close();
  }
}

async function runRoom({ h, args, outDir, signal, measurements, details }) {
  const config = parseRoomArgs(args);
  const deliveries = new RoomDeliveries();
  let complete = false;
  try {
    await measureRoom(h, config, deliveries, signal);
    complete = true;
  } finally {
    const outcome = deliveries.result();
    const result = { ...config, ...outcome, pass: complete && outcome.pass };
    await writeFile(join(outDir, "results.json"), `${JSON.stringify(result, null, 2)}\n`);
    measurements.room_delivery = { samples: result.samples, threshold_ms: result.threshold_ms };
    Object.assign(details, { ...config, expected: result.expected, missing: result.missing });
  }
  const { missing } = details;
  if (missing.length) {
    const [{ message, recipient }] = missing;
    throw new Error(
      `${missing.length} room deliveries missed the deadline; first: ${message} to ${recipient}`,
    );
  }
}

async function main() {
  process.exitCode = await runHosted(runRoom, {
    hosted: { claude: "fake", script: [], config: { superowners: OWNER } },
    usage: "[--people N] [--seconds S]",
  });
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();
