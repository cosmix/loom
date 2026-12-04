import { execFile } from "node:child_process";
import { setTimeout as delay } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { runHosted } from "./hosted-run.mjs";

const exec = promisify(execFile);
const fixture = fileURLToPath(new URL("../../../scripts/live-history-fixture.sh", import.meta.url));
const FEATURE = "live-history-fixture";
const DOC = `product/${FEATURE}/index.md`;
const PAGE_SIZE = 50;
const DOC_BYTES = 1_000_000;
const REINDEX_MS = 15 * 60 * 1000;
const REQUEST_MS = 30_000;
const READY_MS = 60_000;

function versionCount(args) {
  if (args.length === 0) return 10_000;
  const [option, value] = args;
  const count = Number(value);
  if (
    args.length !== 2 ||
    option !== "--versions" ||
    !/^[1-9][0-9]*$/.test(value) ||
    !Number.isSafeInteger(count)
  ) {
    throw new Error("Expected --versions followed by a positive integer");
  }
  return count;
}

function historyClient(h, signal) {
  const cookie = h.cookieFor("history-reader");
  return async (route, fields, runSignal = signal) => {
    const origin = h.origin;
    const endpoint = `/api/history${route}?${new URLSearchParams(fields)}`;
    const requestSignal = AbortSignal.any([runSignal, AbortSignal.timeout(REQUEST_MS)]);
    try {
      const start = performance.now();
      const response = await fetch(new URL(endpoint, origin), {
        headers: { Cookie: cookie, Origin: origin },
        redirect: "manual",
        signal: requestSignal,
      });
      if (response.status !== 200) {
        throw new Error(`HTTP ${response.status}: ${await response.text()}`);
      }
      const body = await response.json();
      return { body, elapsed: performance.now() - start };
    } catch (error) {
      throw new Error(`GET ${endpoint} failed: ${error.message}`, { cause: error });
    }
  };
}

function historyPage(body) {
  if (
    body?.feature !== FEATURE ||
    !Array.isArray(body.versions) ||
    typeof body.more !== "boolean"
  ) {
    throw new Error(`Invalid history page for ${FEATURE}`);
  }
  return body.versions;
}

async function restartReady(h, signal) {
  signal.throwIfAborted();
  await h.restart();
  // The harness reports the listen address while the project is still loading.
  const deadline = AbortSignal.timeout(READY_MS);
  const waiting = AbortSignal.any([signal, deadline]);
  try {
    while (true) {
      const response = await fetch(new URL("/readyz", h.origin), {
        redirect: "manual",
        signal: waiting,
      });
      const body = await response.text();
      if (response.status === 200) return;
      if (response.status !== 503 || body !== "not ready") {
        throw new Error(`GET /readyz failed: HTTP ${response.status}: ${body}`);
      }
      await delay(250, undefined, { signal: waiting });
    }
  } catch (error) {
    signal.throwIfAborted();
    if (!deadline.aborted) throw error;
    throw new Error(`Planner was not ready after ${READY_MS / 1000}s`, { cause: error });
  }
}

async function waitForReindex(request, versions, tip, signal) {
  const deadline = AbortSignal.timeout(REINDEX_MS);
  const waiting = AbortSignal.any([signal, deadline]);
  const expected = Math.min(versions, PAGE_SIZE);
  let count = 0;
  try {
    while (true) {
      const { body } = await request("", { path: DOC }, waiting);
      const rows = historyPage(body);
      count = rows.length;
      // Reindex inserts oldest first. Seeing the tip means the whole chain has been visited.
      if (rows[0]?.id === tip) {
        if (count < expected) {
          throw new Error(
            `Startup reindex returned a short timeline: expected ${expected} rows, got ${count}`,
          );
        }
        return;
      }
      await delay(500, undefined, { signal: waiting });
    }
  } catch (error) {
    signal.throwIfAborted();
    if (!deadline.aborted) throw error;
    throw new Error(
      `Startup reindex timed out after ${REINDEX_MS / 1000}s waiting for ${expected} rows and tip ${tip} (${count} rows last seen)`,
      { cause: error },
    );
  }
}

async function verifyFeatureCount(request, expected) {
  const seen = new Set();
  const fields = { feature: FEATURE };
  while (true) {
    const { body } = await request("/feature", fields);
    const rows = historyPage(body);
    for (const { path, gone, version } of rows) {
      if (path !== DOC || gone || version.kind !== "edit" || version.checkpoints !== 1) {
        throw new Error(`Unexpected feature history entry for ${path}: ${version.id}`);
      }
      if (seen.has(version.id)) throw new Error(`Repeated feature history row ${version.id}`);
      seen.add(version.id);
    }
    if (!body.more) break;
    if (seen.size >= expected) {
      throw new Error(`Feature history contains more than the expected ${expected} rows`);
    }
    if (rows.length !== PAGE_SIZE) {
      throw new Error(`Short feature history page: expected ${PAGE_SIZE} rows, got ${rows.length}`);
    }
    fields.before = rows.at(-1).version.id;
  }
  if (seen.size !== expected) {
    throw new Error(`Feature history contains ${seen.size} rows, expected ${expected}`);
  }
  return seen.size;
}

async function measureHistory(request, versions, tip, measurements) {
  // Measure each first request after restart, including downloading and parsing its JSON.
  const { body: timeline, elapsed } = await request("", { path: DOC });
  measurements.timeline = { samples: [elapsed], threshold_ms: 1000 };
  const rows = historyPage(timeline);
  const expected = Math.min(versions, PAGE_SIZE);
  if (rows.length !== expected || timeline.more !== versions > PAGE_SIZE) {
    throw new Error(
      `Expected ${expected} timeline rows with more=${versions > PAGE_SIZE}, got ${rows.length} with more=${timeline.more}`,
    );
  }
  if (rows[0].id !== tip) throw new Error(`Timeline does not start at fixture tip ${tip}`);

  const from = versions === 1 ? tip : rows[1].id;
  const to = versions === 1 ? "current" : tip;
  const comparison = await request("/compare", { path: DOC, from, to });
  measurements.comparison = { samples: [comparison.elapsed], threshold_ms: 2000 };
  const { before, after, passages } = comparison.body;
  if (comparison.body.from !== from || comparison.body.to !== to) {
    throw new Error(`Comparison returned unexpected endpoints for ${from} to ${to}`);
  }
  if (
    typeof before !== "string" ||
    typeof after !== "string" ||
    Buffer.byteLength(before) !== DOC_BYTES ||
    Buffer.byteLength(after) !== DOC_BYTES
  ) {
    throw new Error(`Expected two ${DOC_BYTES}-byte documents in the comparison`);
  }
  if (before === after || !Array.isArray(passages) || passages.length === 0) {
    throw new Error(`Comparison from ${from} to ${to} returned no changed passages`);
  }
}

async function runHistory({ h, args, signal, measurements, details }) {
  const versions = versionCount(args);
  Object.assign(details, { feature: FEATURE, path: DOC, versions });
  // Keep the watcher from publishing an extra version when the fixture file is created.
  await h.kill("SIGTERM");
  signal.throwIfAborted();
  const { stdout } = await exec(fixture, [h.repo, String(versions)], { signal });
  const tip = stdout.trim();
  if (!/^[0-9a-f]{40}$/.test(tip)) throw new Error("The fixture did not report a Git commit id");

  await restartReady(h, signal);
  const request = historyClient(h, signal);
  await waitForReindex(request, versions, tip, signal);
  details.reindexed_rows = await verifyFeatureCount(request, versions);

  await restartReady(h, signal);
  await measureHistory(request, versions, tip, measurements);
}

process.exitCode = await runHosted(runHistory, { usage: "[--versions N]" });
