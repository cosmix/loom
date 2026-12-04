import { spawn } from "node:child_process";
import { EventEmitter } from "node:events";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { consumeChildMarker } from "./hosted-launch.mjs";
import { runHosted } from "./hosted-run.mjs";

vi.mock("node:child_process", () => ({ spawn: vi.fn(), spawnSync: vi.fn(() => ({ stdout: "" })) }));
vi.mock("../hosted/harness.mjs", () => ({
  startHosted: vi.fn().mockResolvedValue({}),
  stopHostedRuns: vi.fn().mockResolvedValue(undefined),
}));
vi.mock("./hosted-launch.mjs", async (importOriginal) => {
  const actual = await importOriginal();
  return { ...actual, consumeChildMarker: vi.fn(actual.consumeChildMarker) };
});

const argv = process.argv;
let outDir;
let reportPath;

beforeEach(() => {
  outDir = mkdtempSync(join(tmpdir(), "live-load-test-"));
  reportPath = join(outDir, "report.json");
  process.argv = [process.execPath, "live-restart.mjs", process.execPath, outDir];
});

afterEach(() => {
  process.argv = argv;
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.unstubAllEnvs();
  rmSync(outDir, { recursive: true, force: true });
});

it("clears a stale report before launching the child", async () => {
  writeFileSync(reportPath, JSON.stringify({ pass: true }));
  let reportAtLaunch;
  spawn.mockImplementationOnce(() => {
    reportAtLaunch = existsSync(reportPath);
    const child = new EventEmitter();
    queueMicrotask(() => child.emit("exit", 1));
    return child;
  });

  expect(await runHosted(vi.fn())).toBe(1);
  expect(reportAtLaunch).toBe(false);
  expect(JSON.parse(readFileSync(reportPath, "utf8"))).toMatchObject({
    pass: false,
    errors: [expect.stringContaining("without writing report.json")],
  });
});

it("records partial results and the stuck step before exiting on deadline", async () => {
  consumeChildMarker.mockReturnValueOnce(true);
  vi.stubEnv("HOSTED_OUT", outDir);
  vi.stubEnv("HOSTED_SCRATCH", outDir);
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  const forcedExit = new Error("forced exit");
  const exit = vi.spyOn(process, "exit").mockImplementation(() => {
    throw forcedExit;
  });
  const entered = Promise.withResolvers();
  const finish = Promise.withResolvers();
  let step = "starting the planner";
  const run = runHosted(
    async ({ measurements, details }) => {
      measurements.loss = { samples: [12], threshold_ms: 20 };
      details.exit_status = 137;
      step = "replaying offline text";
      entered.resolve();
      await finish.promise;
    },
    { deadline: { ms: 20, currentStep: () => step } },
  );
  try {
    await Promise.race([entered.promise, run]);
    vi.advanceTimersByTime(19);
    expect(exit).not.toHaveBeenCalled();
    expect(() => vi.advanceTimersByTime(1)).toThrow(forcedExit);
    expect(exit).toHaveBeenCalledWith(1);
    expect(JSON.parse(readFileSync(reportPath, "utf8"))).toMatchObject({
      pass: false,
      measurements: { loss: { samples: [12], threshold_ms: 20, pass: true } },
      details: { exit_status: 137 },
      errors: [expect.stringContaining("20 ms at: replaying offline text")],
    });
  } finally {
    finish.resolve();
    await run;
  }
});
