import { createHash, randomUUID } from "node:crypto";
import { readFile } from "node:fs/promises";
import { constants } from "node:os";
import { join } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import * as Y from "yjs";
import { runHosted } from "./live-load/hosted-run.mjs";
import { recordRecovery, typeUntilKill } from "./live-load/restart-timing.mjs";

const FEATURE = "alpha";
const DOC = `product/${FEATURE}/section_01.md`;
const TYPISTS = ["restart-alice", "restart-bob"];
const TYPING_MS = 8500;
const KEYSTROKE_MS = 100;
const RECOVERY_MS = 60_000;
const WATCHDOG_MS = 300_000;

async function waitReady(h, signal) {
  for (;;) {
    const response = await fetch(new URL("/readyz", h.origin), { signal, redirect: "manual" });
    const body = await response.text();
    if (response.status === 200) return;
    if (response.status !== 503 || body !== "not ready") {
      throw new Error(`GET /readyz failed: HTTP ${response.status}: ${body}`);
    }
    await delay(250, undefined, { signal });
  }
}

function acknowledge(typist, message) {
  const { doc, strokes } = typist;
  if (!typist.tracking || message.type !== "live" || message.channel !== doc.channel) return;
  if (message.event === "edit_refused") {
    throw new Error(`${typist.id}: edit refused: ${message.reason}`);
  }
  if (message.event !== "ack") return;
  const bytes = Buffer.from(message.state_vector, "base64");
  const clock = Y.decodeStateVector(bytes).get(doc.ydoc.clientID) ?? 0;
  const at = performance.now();
  const previous = typist.accepted;
  while (typist.accepted < strokes.length && strokes[typist.accepted].clock <= clock) {
    strokes[typist.accepted].acceptedAt = at;
    typist.accepted++;
  }
  if (typist.accepted > previous) {
    typist.ackAt = at;
    typist.onAck?.();
  }
}

async function withTypists(h, signal, exercise) {
  const { connect } = await import("./live-load/client.mjs");
  const done = new AbortController();
  const active = AbortSignal.any([signal, done.signal]);
  const typists = TYPISTS.map((id, index) => ({
    id,
    prepend: index === 0,
    strokes: [],
    accepted: 0,
    tracking: true,
  }));
  try {
    for (const typist of typists) {
      active.throwIfAborted();
      const { origin } = h;
      typist.client = await connect({ url: origin, origin, cookie: h.cookieFor(typist.id) });
      active.throwIfAborted();
      typist.doc = await typist.client.openDoc(DOC);
      if (!typist.doc.editable)
        throw new Error(`${typist.id} opened ${DOC} without edit permission`);
      typist.client.onJson((message) => acknowledge(typist, message));
    }
    active.throwIfAborted();
    return await exercise(typists, active);
  } finally {
    done.abort();
    for (const { client } of typists) client?.close();
  }
}

function raceClients(typists, operation) {
  return Promise.race([
    operation,
    ...typists.map(({ id, client }) =>
      client.failed.catch((error) => {
        throw new Error(`${id}: ${error.message}`, { cause: error });
      }),
    ),
  ]);
}

function type(typist, round) {
  const { doc, id, prepend, strokes } = typist;
  const token = `[${round}:${id}:${strokes.length + 1}]`;
  const sentAt = performance.now();
  // The protocol client sends the update synchronously from the insertion.
  doc.ytext.insert(prepend ? 0 : doc.ytext.length, `${token}\n`);
  const clock = Y.getState(doc.ydoc.store, doc.ydoc.clientID);
  const stroke = { token, sentAt, clock };
  strokes.push(stroke);
  return stroke;
}

function summarizeLoss({ id, strokes, accepted }, durable) {
  const lastAccepted = strokes[accepted - 1];
  if (!lastAccepted) throw new Error(`${id}: no keystroke was acknowledged before shutdown`);
  const lastWritten = strokes.findLastIndex(({ token }) => durable.has(token));
  if (lastWritten < 0) throw new Error(`${id}: the stopped planner's file contains no typed text`);
  if (strokes.slice(0, lastWritten).some(({ token }) => !durable.has(token))) {
    throw new Error(`${id}: the file is missing keystrokes before its newest written keystroke`);
  }
  return {
    sent: strokes.length,
    accepted,
    written: lastWritten + 1,
    loss_ms: Math.max(0, lastAccepted.sentAt - strokes[lastWritten].sentAt),
  };
}

function offlineDraft({ id, doc, prepend, strokes }, disk, durable) {
  // Preserve the local text that did not make it to disk, including edits that
  // were acknowledged before the crash. The two typists edit opposite ends.
  const typed = new Set(strokes.map(({ token }) => token));
  const local = doc.ytext
    .toString()
    .split("\n")
    .filter((line) => typed.has(line));
  if (local.length !== strokes.length) throw new Error(`${id}: local replica lost typed text`);
  const missing = local
    .filter((line) => !durable.has(line))
    .map((line) => `${line}\n`)
    .join("");
  return {
    draft_id: randomUUID(),
    path: DOC,
    base_hash: normalizedHash(disk),
    base_text: disk,
    text: prepend ? missing + disk : disk + missing,
  };
}

function normalizedHash(text) {
  const normalized = text
    .replace(/\r\n?/g, "\n")
    .split("\n")
    .map((line) => line.replace(/[ \t]+$/g, ""))
    .join("\n");
  return `sha256:${createHash("sha256").update(normalized).digest("hex")}`;
}

async function returnDraft(h, id, draft, signal) {
  const { origin } = h;
  const response = await fetch(new URL("/api/live/return", origin), {
    method: "POST",
    headers: { Cookie: h.cookieFor(id), Origin: origin, "Content-Type": "application/json" },
    body: JSON.stringify(draft),
    redirect: "manual",
    signal,
  });
  if (response.status !== 200) {
    throw new Error(
      `${id}: offline return failed (HTTP ${response.status}): ${await response.text()}`,
    );
  }
  const { overlaps } = await response.json();
  const offset = (value) => Number.isSafeInteger(value) && value >= 0;
  if (
    !Array.isArray(overlaps) ||
    overlaps.some((range) => !offset(range?.start) || !offset(range.end) || range.end < range.start)
  ) {
    throw new Error(`${id}: invalid UTF-16 overlap ranges from offline return`);
  }
  return overlaps.length;
}

async function stopWhileTyping(h, round, killSignal, signal, result) {
  return withTypists(h, signal, async (typists, active) => {
    const { exited, ack_age_ms: ackAgeByTypist } = await raceClients(
      typists,
      typeUntilKill({
        typists,
        typingMs: TYPING_MS,
        intervalMs: KEYSTROKE_MS,
        type: (typist) => type(typist, round),
        kill: () => h.kill(killSignal),
        signal: active,
      }),
    );
    for (const { id } of typists) result.typists[id] = { ack_age_ms: ackAgeByTypist[id] };
    progress(`${round}: waiting for the planner to exit`);
    const status = await exited;
    progress(`${round}: planner exited ${status}; reading the file`);
    result.exit_status = status;
    const expected = killSignal === "SIGKILL" ? 128 + constants.signals.SIGKILL : 0;
    if (status !== expected) {
      throw new Error(`Planner did not exit as expected after ${killSignal}: status ${status}`);
    }
    active.throwIfAborted();
    const disk = await readFile(join(h.repo, "doc", DOC), { encoding: "utf8", signal: active });
    const durable = new Set(disk.split("\n"));
    return typists.map((typist) => {
      const { id, doc, strokes } = typist;
      Object.assign(result.typists[id], summarizeLoss(typist, durable));
      return {
        id,
        incarnation: doc.incarnation,
        tokens: strokes.map(({ token }) => token),
        draft: offlineDraft(typist, disk, durable),
      };
    });
  });
}

async function waitForReplay(typists, offline, signal) {
  const tokens = offline.flatMap((entry) => entry.tokens);
  for (;;) {
    const missing = typists.flatMap(({ id, doc }) => {
      const lines = new Set(doc.ytext.toString().split("\n"));
      const token = tokens.find((value) => !lines.has(value));
      return token ? [`${id} is missing ${token}`] : [];
    });
    if (!missing.length) return;
    try {
      await delay(25, undefined, { signal });
    } catch (error) {
      throw new Error(`Offline replay incomplete: ${missing.join(", ")}`, { cause: error });
    }
  }
}

async function waitForEdits(typists, round, start, signal, result, measurement) {
  signal.throwIfAborted();
  const edits = typists.map((typist) => type(typist, `${round}-recovered`));
  for (;;) {
    const late = [];
    for (const [index, { id }] of typists.entries()) {
      const { acceptedAt } = edits[index];
      if (acceptedAt !== undefined) {
        const elapsed = acceptedAt - start;
        recordRecovery(result.typists[id], measurement, elapsed);
        if (elapsed <= RECOVERY_MS) continue;
      }
      late.push(id);
    }
    if (!late.length) return;
    try {
      await delay(25, undefined, { signal });
    } catch (error) {
      throw new Error(`No edit acknowledged within ${RECOVERY_MS} ms for ${late.join(", ")}`, {
        cause: error,
      });
    }
  }
}

async function measureRecovery({ h, round, offline, signal, result, measurement }) {
  const start = performance.now();
  const deadline = AbortSignal.any([signal, AbortSignal.timeout(RECOVERY_MS)]);
  await h.restart();
  await waitReady(h, deadline);
  await withTypists(h, deadline, async (typists, active) => {
    const resume = async () => {
      for (const [index, { id, draft, incarnation }] of offline.entries()) {
        if (typists[index].doc.incarnation === incarnation) {
          throw new Error(`${id}: live document did not restart`);
        }
        result.typists[id].overlap_count = await returnDraft(h, id, draft, active);
      }
      await waitForReplay(typists, offline, active);
      await waitForEdits(typists, round, start, active, result, measurement);
    };
    await raceClients(typists, resume());
  });
}

let step = "starting the planner";

function progress(name) {
  step = name;
  console.error(`restart run ${(performance.now() / 1000).toFixed(1)} s: ${name}`);
}

async function runRestart({ h, args, signal, measurements, details }) {
  if (args.length) throw new Error("The restart run accepts only a binary path and a scratch dir");
  progress("waiting for readiness");
  await waitReady(h, AbortSignal.any([signal, AbortSignal.timeout(RECOVERY_MS)]));
  progress("granting roles");
  for (const id of TYPISTS) {
    signal.throwIfAborted();
    await h.grant(FEATURE, id, "editor");
  }
  details.path = DOC;
  for (const [killSignal, threshold_ms] of [
    ["SIGKILL", 2000],
    ["SIGTERM", 0],
  ]) {
    const round = killSignal.toLowerCase();
    const result = { typists: {} };
    details[round] = result;
    const loss = { samples: [], threshold_ms };
    const recovery = { samples: [], threshold_ms: RECOVERY_MS };
    measurements[`${round}_loss`] = loss;
    measurements[`${round}_recovery`] = recovery;
    progress(`${round}: typing until the kill`);
    const offline = await stopWhileTyping(h, round, killSignal, signal, result);
    loss.samples.push(Math.max(...Object.values(result.typists).map(({ loss_ms }) => loss_ms)));
    progress(`${round}: restarting and replaying offline text`);
    await measureRecovery({ h, round, offline, signal, result, measurement: recovery });
  }
  progress("stopping the planner");
}

process.exitCode = await runHosted(runRestart, {
  hosted: { config: { superowners: "restart-owner" } },
  deadline: { ms: WATCHDOG_MS, currentStep: () => step },
});
