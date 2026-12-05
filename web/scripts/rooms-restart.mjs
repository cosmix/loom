import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { constants } from "node:os";
import { setTimeout as delay } from "node:timers/promises";
import { pathToFileURL } from "node:url";
import { runHosted } from "./live-load/hosted-run.mjs";
import {
  openRoom,
  postRoom,
  roomRequest,
  waitForRoom,
  waitForRoomPlanner,
} from "./live-load/room-run.mjs";

const OWNER = "room-restart-owner";
const INTERRUPTED = "Hold this turn for the restart.";
const QUEUED = "Keep this request queued through the restart.";
const NEW_REQUEST = "Answer the first new request after restarting.";
const ANSWER_MS = 60_000;
const REOPEN_OBSERVE_MS = 2500;
const HOSTED = {
  claude: "fake",
  config: { superowners: OWNER, claude_turns: 2 },
  script: [{ delayMs: 60_000 }],
};

async function withClient(h, signal, run) {
  await waitForRoomPlanner(h, signal);
  const { connect } = await import("./live-load/client.mjs");
  const url = h.url;
  const client = await connect({ url, origin: h.origin, cookie: h.cookieFor(OWNER) });
  try {
    signal.throwIfAborted();
    return await run(client);
  } finally {
    client.close();
  }
}

function addressedText(prompt) {
  // A continuation opening can quote old requests as context. Only an addressed delivery's
  // final line identifies the message that started this turn.
  const blocks = [...prompt.matchAll(/^```loom-room\n([^\n]+)\n```$/gm)];
  const block = blocks.at(-1);
  if (!block) return undefined;
  const precedingLine = prompt.slice(0, block.index).trimEnd().split("\n").at(-1);
  if (precedingLine.startsWith("This conversation continues after a planner restart.")) {
    return undefined;
  }
  const addressed = JSON.parse(block[1]).at(-1);
  return addressed?.to_claude === true ? addressed.text : undefined;
}

function deliveryCount(prompts, text) {
  return prompts.filter(({ prompt }) => addressedText(prompt) === text).length;
}

function outcome(snapshot, message) {
  return snapshot.turns.find((turn) => turn.message === message)?.outcome;
}

async function seedEndedRoom(client, signal) {
  const { chat, id } = await postRoom(
    client,
    { chat: null, text: "Room to end before restart." },
    signal,
  );
  await waitForRoom(
    client,
    chat,
    signal,
    (snapshot) => outcome(snapshot, id) === "finished",
    "the ended fixture's opening turn to finish",
  );
  await roomRequest(
    client,
    { command: "end", chat, client_id: randomUUID() },
    (frame) => frame.room === "ended" && frame.chat === chat,
    signal,
  );
  assert.equal((await openRoom(client, chat, signal)).chat.state, "ended");
  return chat;
}

async function seedRooms(h, signal) {
  return withClient(h, signal, async (client) => {
    const { chat, id } = await postRoom(
      client,
      { chat: null, text: INTERRUPTED, to_claude: true },
      signal,
    );
    const deadline = AbortSignal.any([signal, AbortSignal.timeout(30_000)]);
    await waitForRoom(
      client,
      chat,
      deadline,
      (snapshot) => outcome(snapshot, id) === "running",
      "the first Claude turn to start",
    );
    // Finish setting up the second room with time left for the graceful drain to interrupt.
    const setup = AbortSignal.any([signal, AbortSignal.timeout(20_000)]);
    const { id: queued } = await postRoom(client, { chat, text: QUEUED, to_claude: true }, setup);
    const ended = await seedEndedRoom(client, setup);
    const snapshot = await openRoom(client, chat, setup);
    assert.equal(outcome(snapshot, id), "running");
    assert.ok(
      snapshot.queue.some(({ id: message }) => message === queued),
      "the second post is queued",
    );
    assert.equal(deliveryCount(h.fakeClaudePrompts(), INTERRUPTED), 1);
    return { chat, interrupted: id, queued, ended };
  });
}

async function checkRecovery(client, rooms, signal) {
  const { chat, interrupted, ended } = rooms;
  const snapshot = await openRoom(client, chat, signal);
  assert.equal(snapshot.chat.state, "idle");
  assert.equal(outcome(snapshot, interrupted), "interrupted_by_restart");
  assert.equal((await openRoom(client, ended, signal)).chat.state, "ended");
  return snapshot;
}

async function answerAfterRestart(h, rooms, baseline, signal) {
  return withClient(h, signal, async (client) => {
    // Let the room worker tick before sending anything that can legitimately wake the queue.
    await delay(REOPEN_OBSERVE_MS, undefined, { signal });
    const snapshot = await checkRecovery(client, rooms, signal);
    assert.ok(
      snapshot.queue.some(({ id }) => id === rooms.queued),
      "the queued post survived",
    );
    assert.equal(snapshot.messages.find(({ id }) => id === rooms.queued)?.state, "queued");
    assert.equal(h.fakeClaudePrompts().length, baseline, "the reopened planner is dormant");

    const deadline = AbortSignal.any([signal, AbortSignal.timeout(ANSWER_MS)]);
    const sentAt = performance.now();
    const { id } = await postRoom(
      client,
      { chat: rooms.chat, text: NEW_REQUEST, to_claude: true },
      deadline,
    );
    const answered = await waitForRoom(
      client,
      rooms.chat,
      deadline,
      (room) => outcome(room, id) === "finished",
      "the first new request to finish",
    );
    const elapsed = performance.now() - sentAt;
    assert.ok(elapsed <= ANSWER_MS, "the new request was answered within 60 seconds");
    assert.equal(outcome(answered, rooms.queued), "finished", "the queued request already ran");
    const turn = answered.turns.find((turn) => turn.message === id);
    assert.ok(
      turn.turn.items.some((item) => item.type === "text" && item.markdown.trim()),
      "the first new turn recorded a Claude reply",
    );
    return { id, elapsed };
  });
}

async function stopAndReopen(h, stopSignal, expectedStatus, signal) {
  signal.throwIfAborted();
  assert.equal(await h.kill(stopSignal), expectedStatus, `exit status after ${stopSignal}`);
  signal.throwIfAborted();
  await h.restart();
}

async function checkSecondReopen(h, rooms, newMessage, signal) {
  await withClient(h, signal, async (client) => {
    const snapshot = await checkRecovery(client, rooms, signal);
    assert.equal(outcome(snapshot, rooms.queued), "finished");
    assert.equal(outcome(snapshot, newMessage), "finished");
    assert.equal(snapshot.queue.length, 0, "finished messages stay out of the queue");
  });
}

async function restartCase(h, stopSignal, { signal, details, measurements }) {
  const rooms = await seedRooms(h, signal);
  const baseline = h.fakeClaudePrompts().length;
  const expectedStatus = stopSignal === "SIGTERM" ? 0 : 128 + constants.signals.SIGKILL;
  await stopAndReopen(h, stopSignal, expectedStatus, signal);
  const answered = await answerAfterRestart(h, rooms, baseline, signal);

  await stopAndReopen(h, stopSignal, expectedStatus, signal);
  await checkSecondReopen(h, rooms, answered.id, signal);
  await delay(REOPEN_OBSERVE_MS, undefined, { signal });
  const prompts = h.fakeClaudePrompts().slice(baseline);
  const interrupted_deliveries = deliveryCount(prompts, INTERRUPTED);
  const new_deliveries = deliveryCount(prompts, NEW_REQUEST);
  details[stopSignal] = { interrupted_deliveries, new_deliveries };
  assert.equal(interrupted_deliveries, 0, "Claude did not receive the interrupted post again");
  assert.equal(new_deliveries, 1, "Claude received the first new post exactly once");
  measurements[stopSignal] = { samples: [answered.elapsed], threshold_ms: ANSWER_MS };
}

async function runRestart(run) {
  if (run.args.length)
    throw new Error("The room restart run takes only a binary and output directory");
  try {
    await restartCase(run.h, "SIGTERM", run);
  } finally {
    await run.h.stop();
  }

  run.signal.throwIfAborted();
  const { startHosted } = await import("./hosted/harness.mjs");
  const crash = await startHosted(HOSTED);
  try {
    await restartCase(crash, "SIGKILL", run);
  } finally {
    await crash.stop();
  }
}

async function main() {
  process.exitCode = await runHosted(runRestart, { hosted: HOSTED });
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();
