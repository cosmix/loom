import { EventEmitter } from "node:events";
import { mkdirSync, mkdtempSync } from "node:fs";
import { rm } from "node:fs/promises";
import { spawn, spawnSync } from "node:child_process";
import { beforeEach, expect, it, vi } from "vitest";
import { runHosted } from "./hosted-run.mjs";

const signals = new EventEmitter();
vi.mock("./hosted-launch.mjs", async (importOriginal) => {
  const actual = await importOriginal();
  return { ...actual, withLaunchSignals: (run) => actual.withLaunchSignals(run, signals) };
});

vi.mock("node:fs", () => ({
  accessSync: vi.fn(),
  constants: { X_OK: 1 },
  existsSync: () => false,
  mkdirSync: vi.fn(),
  mkdtempSync: vi.fn((prefix) => prefix + "unique"),
  realpathSync: (path) => path,
  statSync: () => ({ isFile: () => true }),
  readdirSync: vi.fn(),
  writeFileSync: vi.fn(),
}));
vi.mock("node:fs/promises", () => ({ rm: vi.fn() }));
vi.mock("node:child_process", () => ({ spawn: vi.fn(), spawnSync: vi.fn() }));

beforeEach(() => vi.clearAllMocks());

async function run() {
  const argv = process.argv;
  process.argv = ["node", "run.mjs", "/loom", "/output"];
  try {
    return await runHosted(vi.fn());
  } finally {
    process.argv = argv;
  }
}

it.each([
  ["SIGINT", 130],
  ["SIGTERM", 143],
])("test_setup_%s_and_repeated_cleanup_signals_remove_both_directories", async (signal, status) => {
  const handled = [];
  mkdirSync.mockImplementationOnce(() => handled.push(signals.emit(signal)));
  spawnSync.mockImplementationOnce(() => {
    handled.push(signals.emit("SIGTERM"));
    return { stdout: "" };
  });
  const remove = async () => {
    await Promise.resolve();
    handled.push(signals.emit("SIGTERM"));
  };
  rm.mockImplementationOnce(remove).mockImplementationOnce(remove);
  expect(await run()).toBe(status);
  expect(spawn).not.toHaveBeenCalled();
  expect(handled).toEqual([true, true, true, true]);
  expect(mkdtempSync.mock.calls).toEqual([["/output/live-run-"], ["/tmp/lhl-"]]);
  expect(rm.mock.calls.map(([dir]) => dir)).toEqual(["/tmp/lhl-unique", "/output/live-run-unique"]);
  expect(signals.eventNames()).toEqual([]);
});

it("test_signal_after_child_exit_overrides_success_and_finishes_cleanup", async () => {
  const child = new EventEmitter();
  spawn.mockImplementationOnce(() => {
    queueMicrotask(() => child.emit("exit", 0));
    return child;
  });
  spawnSync.mockImplementationOnce(() => {
    signals.emit("SIGTERM");
    signals.emit("SIGINT");
    return { stdout: "" };
  });
  expect(await run()).toBe(143);
  expect(rm).toHaveBeenCalledTimes(2);
  expect(signals.eventNames()).toEqual([]);
});
