import { randomUUID } from "node:crypto";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { setImmediate } from "node:timers/promises";

export const SIGNAL_STATUS = { SIGINT: 130, SIGTERM: 143 };

export function watchSignals(onSignal, events = process) {
  const interrupt = () => onSignal("SIGINT");
  const terminate = () => onSignal("SIGTERM");
  events.on("SIGINT", interrupt);
  events.on("SIGTERM", terminate);
  return () => {
    events.off("SIGINT", interrupt);
    events.off("SIGTERM", terminate);
  };
}

export async function withLaunchSignals(run, events = process) {
  const state = {};
  const unwatch = watchSignals((name) => {
    state.status ??= SIGNAL_STATUS[name];
    state.forward?.(name);
  }, events);
  try {
    let code;
    try {
      code = await run(state);
    } finally {
      // Dispatch signals queued during synchronous resource creation or disposal.
      await setImmediate();
    }
    return state.status ?? code;
  } catch (error) {
    if (!state.status) throw error;
    console.error(error);
    return state.status;
  } finally {
    unwatch();
  }
}

export function createTmuxDir(tmpDir, makeDir = mkdtempSync) {
  try {
    return makeDir("/tmp/lhl-");
  } catch (error) {
    if (!tmpDir || tmpDir === "/tmp") throw error;
    return makeDir(join(tmpDir, "lhl-"));
  }
}

const MARKER_ENV = "LOOM_LIVE_LOAD_CHILD";
const MARKER_PREFIX = "--loom-live-child=";

export function childInvocation(argv, env) {
  const marker = randomUUID();
  return { args: [...argv, MARKER_PREFIX + marker], env: { ...env, [MARKER_ENV]: marker } };
}

export function consumeChildMarker(argv, env, bun) {
  const marker = env[MARKER_ENV];
  delete env[MARKER_ENV];
  if (!marker && !argv.at(-1)?.startsWith(MARKER_PREFIX)) return false;
  if (!marker || argv.pop() !== MARKER_PREFIX + marker) {
    throw new Error("Invalid hosted child marker");
  }
  if (!bun) throw new Error("Hosted child requires Bun, but bun on PATH did not start Bun");
  return true;
}

/** A parent cleanup failure after the child wrote a passing report must not leave it passing. */
export function failReport(reportPath, cause) {
  try {
    const report = JSON.parse(readFileSync(reportPath, "utf8"));
    report.pass = false;
    report.errors = [...(report.errors ?? []), `Hosted cleanup failed: ${cause}`];
    writeFileSync(reportPath, `${JSON.stringify(report, null, 2)}\n`);
  } catch {
    // An unreadable report already fails any reader that parses it.
  }
}
