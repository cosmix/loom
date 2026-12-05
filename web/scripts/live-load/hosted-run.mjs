import { spawn, spawnSync } from "node:child_process";
import {
  accessSync,
  constants,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  realpathSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { rm } from "node:fs/promises";
import { constants as osConstants } from "node:os";
import { join, resolve } from "node:path";
import {
  childInvocation,
  consumeChildMarker,
  createTmuxDir,
  failReport,
  SIGNAL_STATUS,
  watchSignals,
  withLaunchSignals,
} from "./hosted-launch.mjs";
import { verdict } from "./stats.mjs";

// The harness allows 30s for startup and 35s for graceful shutdown.
const SHUTDOWN_TIMEOUT_MS = 75_000;

function killGroup(pid) {
  if (!pid) return;
  try {
    process.kill(-pid, "SIGKILL");
  } catch (error) {
    if (error.code !== "ESRCH") throw error;
  }
}

function stopDetachedBrowsers(scratchDir) {
  // Playwright's browser can have a separate process group.
  const marker = ` --user-data-dir=${scratchDir}/playwright_chromiumdev_profile-`;
  const result = spawnSync("ps", ["-axww", "-o", "pgid=", "-o", "command="], {
    encoding: "utf8",
    timeout: 5000,
  });
  for (const line of (result.stdout ?? "").split("\n")) {
    const match = /^\s*(\d+)\s+(.*)$/.exec(line);
    if (match?.[2].includes(marker)) killGroup(Number(match[1]));
  }
}

function stopTmux(tmuxDir) {
  const socketDir = join(tmuxDir, `tmux-${process.getuid()}`);
  if (!existsSync(socketDir)) return;
  for (const entry of readdirSync(socketDir, { withFileTypes: true })) {
    if (!entry.isSocket()) continue;
    spawnSync("tmux", ["-S", join(socketDir, entry.name), "-f", "/dev/null", "kill-server"], {
      stdio: "ignore",
      timeout: 5000,
    });
  }
}

async function supervise(env, signals) {
  if (signals.status) return signals.status;
  const invocation = childInvocation(process.argv.slice(1), { ...process.env, ...env });
  const child = spawn(globalThis.Bun ? process.execPath : "bun", invocation.args, {
    detached: true,
    env: invocation.env,
    stdio: "inherit",
  });
  let timer;
  signals.forward = (signal) => {
    if (timer) {
      killGroup(child.pid);
      return;
    }
    child.kill(signal);
    timer = setTimeout(() => killGroup(child.pid), SHUTDOWN_TIMEOUT_MS);
  };
  try {
    return await new Promise((resolveExit, reject) => {
      child.once("error", reject);
      child.once("exit", (status, signal) => {
        resolveExit(status ?? 128 + (osConstants.signals[signal] ?? 0));
      });
    });
  } finally {
    clearTimeout(timer);
    delete signals.forward;
    killGroup(child.pid);
  }
}

async function launchChild(binaryPath, outDir, signals) {
  const binary = realpathSync(binaryPath);
  accessSync(binary, constants.X_OK);
  if (!statSync(binary).isFile()) throw new Error(`Loom binary must be a file: ${binary}`);
  const scratchDir = mkdtempSync(join(outDir, "live-run-"));
  let tmuxDir;
  try {
    // Keep the tmux socket pathname short regardless of the output pathname.
    tmuxDir = createTmuxDir(process.env.TMPDIR);
    return await supervise(
      {
        HOSTED_BINARY: binary,
        HOSTED_OUT: outDir,
        HOSTED_SCRATCH: scratchDir,
        TMUX_TMPDIR: tmuxDir,
        TMPDIR: scratchDir,
      },
      signals,
    );
  } finally {
    try {
      if (tmuxDir) stopTmux(tmuxDir);
      stopDetachedBrowsers(scratchDir);
    } finally {
      try {
        if (tmuxDir) await rm(tmuxDir, { recursive: true, force: true });
      } finally {
        await rm(scratchDir, { recursive: true, force: true });
      }
    }
  }
}

async function launch(binaryPath, outPath, signals) {
  mkdirSync(outPath, { recursive: true });
  const outDir = realpathSync(outPath);
  const reportPath = join(outDir, "report.json");
  if (existsSync(reportPath)) await rm(reportPath, { force: true });
  let status;
  let error;
  try {
    status = await launchChild(binaryPath, outDir, signals);
  } catch (cause) {
    if (existsSync(reportPath)) {
      failReport(reportPath, cause);
      throw cause;
    }
    error = String(cause);
  }
  if (existsSync(reportPath)) return status;
  const result = recordReport(outDir, {}, {}, [
    error ?? `Hosted child exited with status ${status} without writing report.json`,
  ]);
  return status || result;
}

function recordReport(outDir, measurements, details, errors) {
  const results = Object.fromEntries(
    Object.entries(measurements).map(([kind, measurement]) => [
      kind,
      { ...measurement, ...verdict(measurement) },
    ]),
  );
  const checks = Object.entries(results);
  if (!checks.length && !errors.length) errors.push("No latency checks were recorded");
  const pass = errors.length === 0 && checks.every(([, result]) => result.pass);
  const report = { pass, measurements: results, details, errors };
  writeFileSync(join(outDir, "report.json"), `${JSON.stringify(report, null, 2)}\n`);
  for (const [kind, { p95, pass: passed, samples, threshold_ms }] of checks) {
    const summary = samples.length ? `p95 ${p95.toFixed(2)} ms` : "no samples";
    const status = passed ? "PASS" : "FAIL";
    console.log(
      `${kind}: ${summary} (${samples.length} samples, limit ${threshold_ms} ms) ${status}`,
    );
  }
  for (const error of errors) console.error(error);
  console.log(`Run ${pass ? "PASS" : "FAIL"}`);
  return pass ? 0 : 1;
}

function armDeadline({ ms, currentStep }, recordFailure) {
  return setTimeout(() => {
    // Exit synchronously so the harness can force-kill the planner even if shutdown is stuck.
    process.exit(recordFailure(`Hosted run exceeded ${ms} ms at: ${currentStep()}`));
  }, ms).unref();
}

async function exerciseHosted(exercise, args, { hosted, deadline }) {
  const { HOSTED_OUT: outDir, HOSTED_SCRATCH: scratchDir } = process.env;
  const measurements = {};
  const details = {};
  const errors = [];
  const controller = new AbortController();
  const { signal } = controller;
  const interrupted = Promise.withResolvers();
  let status;
  let harness;
  function report(error) {
    if (error) errors.push(error);
    return recordReport(outDir, measurements, details, errors);
  }
  const timer = deadline && armDeadline(deadline, report);
  const unwatch = watchSignals((name) => {
    status ??= SIGNAL_STATUS[name];
    controller.abort(new Error(`Interrupted by ${name}`));
    interrupted.resolve();
  });
  try {
    harness = await import("../hosted/harness.mjs");
    const h = await harness.startHosted(hosted);
    signal.throwIfAborted();
    await Promise.race([
      exercise({ h, args, outDir, scratchDir, signal, measurements, details }),
      interrupted.promise.then(() => signal.throwIfAborted()),
    ]);
  } catch (error) {
    errors.push(String(error));
  } finally {
    try {
      await harness?.stopHostedRuns();
    } catch (error) {
      errors.push(`Hosted shutdown failed: ${error}`);
    } finally {
      unwatch();
      clearTimeout(timer);
    }
  }
  if (signal.aborted && !errors.includes(String(signal.reason))) errors.push(String(signal.reason));
  const result = report();
  return status ?? result;
}

/**
 * Run a CLI exercise with a hosted harness. Populate measurements[kind] with
 * { samples: number[], threshold_ms: number } and add report metadata to details.
 */
export async function runHosted(exercise, { hosted, deadline, usage = "" } = {}) {
  try {
    const argv = process.argv;
    const child = consumeChildMarker(argv, process.env, globalThis.Bun);
    const [, script, binary, outDir, ...args] = argv;
    if (!binary || !outDir) {
      console.error(`Usage: node ${script} <loom binary> <scratch dir>${usage ? ` ${usage}` : ""}`);
      return 2;
    }
    if (child) return await exerciseHosted(exercise, args, { hosted, deadline });
    return await withLaunchSignals((signals) => launch(resolve(binary), resolve(outDir), signals));
  } catch (error) {
    console.error(error);
    return 1;
  }
}
