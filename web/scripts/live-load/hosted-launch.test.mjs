import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, it, vi } from "vitest";
import {
  childInvocation,
  consumeChildMarker,
  createTmuxDir,
  failReport,
} from "./hosted-launch.mjs";

it("test_tmux_uses_short_path_then_falls_back_to_tmpdir", () => {
  const makeDir = vi.fn((prefix) => prefix + "unique");
  expect(createTmuxDir("/scratch", makeDir)).toBe("/tmp/lhl-unique");
  makeDir.mockClear();
  makeDir.mockImplementationOnce(() => {
    throw Object.assign(new Error("Read-only file system"), { code: "EROFS" });
  });
  expect(createTmuxDir("/scratch", makeDir)).toBe("/scratch/lhl-unique");
  expect(makeDir.mock.calls).toEqual([["/tmp/lhl-"], ["/scratch/lhl-"]]);
});

it("test_wrapped_bun_consumes_child_marker_before_exercise", () => {
  const argv = ["run.mjs", "loom", "out", "--people", "2"];
  const env = { PATH: "/bin" };
  const child = childInvocation(argv, env);
  expect(consumeChildMarker(child.args, child.env, true)).toBe(true);
  expect(child.args).toEqual(argv);
  expect(child.env).toEqual(env);
  expect(consumeChildMarker([...argv], { ...child.env }, true)).toBe(false);
});

it("test_marked_child_fails_without_bun_or_matching_arguments", () => {
  const argv = ["run.mjs", "loom", "out"];
  const first = childInvocation(argv, {});
  const second = childInvocation(argv, {});
  expect(() => consumeChildMarker([...first.args], first.env, false)).toThrow(/requires Bun/);
  expect(() => consumeChildMarker(first.args, second.env, true)).toThrow(
    /Invalid hosted child marker/,
  );
});

it("test_cleanup_failure_rewrites_a_passing_report_as_failed", () => {
  const dir = mkdtempSync(join(tmpdir(), "report-"));
  try {
    const path = join(dir, "report.json");
    writeFileSync(path, JSON.stringify({ pass: true, measurements: {}, details: {}, errors: [] }));
    failReport(path, new Error("tmux kill-server timed out"));
    const report = JSON.parse(readFileSync(path, "utf8"));
    expect(report.pass).toBe(false);
    expect(report.errors).toEqual(["Hosted cleanup failed: Error: tmux kill-server timed out"]);
    expect(report.details).toEqual({});
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
