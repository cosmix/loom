import assert from "node:assert/strict";
import { setTimeout as delay } from "node:timers/promises";
import { chatFrames, fakeClaudePids, until } from "../plan-journeys-kit.mjs";
import { startHosted } from "./harness.mjs";
import { sendButton } from "./live-kit.mjs";

export const options = { claude: "fake", config: { superowners: "ada" } };

function operatorLog(h) {
  // The harness can expose the beginning of a line before the rest of it arrives.
  return h
    .log()
    .split("\n")
    .slice(0, -1)
    .map((line) => JSON.parse(line));
}

async function waitForReady(h) {
  const events = await until(
    "the hosted start and ready events",
    () => {
      const events = operatorLog(h).map(({ event }) => event);
      return events.includes("start") && events.includes("ready") && events;
    },
    30_000,
  );
  assert.ok(!events.includes("stopping"), "the planner should be ready before SIGTERM");
}

async function checkPrerequisites(h) {
  const response = await h.fetchAs("ada", "/api/server", { signal: AbortSignal.timeout(5_000) });
  assert.equal(response.status, 200, "Ada's server status");
  const server = await response.json();
  assert.ok(server.hosted, "the held chat requires a hosted planner");
  if (server.read_only.length > 0) {
    // Hosted server info carries a generic message, while the operator log names the cause.
    const warnings = operatorLog(h)
      .filter(({ event }) => event === "warning")
      .map(({ message }) => message);
    const details = warnings.length ? warnings : server.read_only.map(({ message }) => message);
    assert.fail(`Held chat prerequisites are missing. ${details.join(". ")}`);
  }
}

async function holdChat(page, h) {
  const sent = [];
  page.on("websocket", (socket) => {
    socket.on("framesent", ({ payload }) => {
      if (typeof payload === "string") sent.push(payload);
    });
  });
  const response = await page.goto(`${h.url}/f/alpha/source/product/alpha/index.md`);
  assert.equal(response?.status(), 200, "Ada's alpha document status");
  await page
    .locator("[data-doc-container]")
    .getByText(h.sentinel("alpha"), { exact: true })
    .waitFor();

  const chat = page.getByRole("complementary", { name: "Chat", exact: true });
  const before = new Set(fakeClaudePids());
  await chat.getByRole("button", { name: "Start a chat", exact: true }).click();
  await chat.getByLabel("Message", { exact: true }).fill("@claude Read this alpha document.");
  await sendButton(chat).click();
  const started = await until(
    "the fake Claude process for the alpha chat",
    () => {
      const pids = fakeClaudePids().filter((pid) => !before.has(pid));
      return pids.length > 0 && pids;
    },
    20_000,
  );
  const start = chatFrames(sent).find(({ command }) => command === "post");
  assert.equal(start?.feature, "alpha", "the composer should post to a new chat on alpha");
  return started;
}

function signalStop(h) {
  const start = performance.now();
  return h.kill("SIGTERM").then((status) => ({ status, elapsed: performance.now() - start }));
}

async function probe(h, path) {
  const response = await fetch(new URL(path, h.plannerUrl), { signal: AbortSignal.timeout(1_000) });
  return [response.status, await response.text()];
}

async function watchDrain(h, exit) {
  const exited = exit.then(() => null);
  let samples = 0;
  while (true) {
    // The first probes race the signal handler; the server marks itself stopping before it logs
    // "stopping", so a probe sent after that line must see the drain.
    const signalled = operatorLog(h).some(({ event }) => event === "stopping");
    const probes = Promise.all([probe(h, "/readyz"), probe(h, "/healthz")]).catch((error) => {
      // A probe can lose its connection just as the process exits.
      return Promise.race([
        exited,
        delay(250).then(() => {
          throw error;
        }),
      ]);
    });
    const answers = await Promise.race([exited, probes]);
    if (answers === null) break;
    if (!signalled && answers[0][0] !== 503) {
      if ((await Promise.race([exited, delay(50)])) === null) break;
      continue;
    }
    assert.deepEqual(answers[0], [503, "stopping"], "readiness while draining");
    assert.deepEqual(answers[1], [200, "ok"], "health while draining");
    samples += 1;
    if ((await Promise.race([exited, delay(250)])) === null) break;
  }
  return samples;
}

function verifyExit(h, { status, elapsed }, min, max, run) {
  assert.equal(status, 0, `${run} exit status after SIGTERM`);
  assert.ok(
    elapsed >= min && elapsed <= max,
    `${run} exited after ${Math.round(elapsed)} ms, expected ${min}–${max} ms`,
  );
  const events = operatorLog(h)
    .map(({ event }) => event)
    .filter((event) => event === "stopping" || event === "stopped");
  assert.deepEqual(events, ["stopping", "stopped"], `${run} shutdown log events`);
}

async function stopWithHeldChat(h) {
  await waitForReady(h);
  await checkPrerequisites(h);
  const context = await h.as("ada");
  try {
    const page = await context.newPage();
    await page.setViewportSize({ width: 1440, height: 900 });
    page.setDefaultTimeout(15_000);
    const started = await holdChat(page, h);
    const banner = page.getByRole("status").getByText("The planner is restarting", { exact: true });
    const exit = signalStop(h);
    // Probing starts at the signal: a drain that ends early may leave no time for the banner.
    const [result, samples] = await Promise.all([
      exit,
      watchDrain(h, exit),
      banner.waitFor({ timeout: 15_000 }),
    ]);
    // A drain under a second can finish before the first probe round trip; only a longer one must answer.
    if (result.elapsed > 1_000) {
      assert.ok(samples > 0, "the hosted planner should answer probes during the drain");
    }
    // Chat rooms (a5e4158ad) end a running turn as dormant on a drain (EndCause::Draining) instead
    // of holding the planner for the 25 s deadline, so only the upper bound is meaningful.
    verifyExit(h, result, 0, 28_000, "held chat");
    const remaining = fakeClaudePids().filter((pid) => started.includes(pid));
    assert.deepEqual(remaining, [], "the fake Claude process should exit with the planner");
  } finally {
    await context.close();
  }
}

export default async function (h) {
  await stopWithHeldChat(h);

  const idle = await startHosted({ claude: "none" });
  await waitForReady(idle);
  verifyExit(idle, await signalStop(idle), 0, 5_000, "idle planner");
}
