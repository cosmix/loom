// Frozen contracts for gate time in the plan overview.
//
// Records are built from `sampleRecordJson` the way the Rust serializer
// writes them; `gates` is the optional per-stage key holding a stage's
// verification host-job statistics (common.md of the gate-stats stage).
import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";

import { planStatsSchema, type PlanStageStats, type PlanStats } from "@/api/schema";

import { PlanOverviewDialog } from "./plan-overview-dialog";
import { stageGateText } from "./plan-math";
import { PlanKpis } from "./plan-totals";
import { sampleRecordJson } from "./sample-record";

afterEach(cleanup);

const PINNED_GATES = {
  runs: 3,
  failed: 1,
  wall_secs: 600,
  runs_first: 1,
  runs_continued: 1,
  runs_confirming: 0,
  runs_forced: 0,
  runs_answered: 1,
  wait_secs: 12,
  criteria_run: 14,
  criteria_cached: 5,
  criteria_held: 4,
  criteria_answered: 3,
  held_pass_secs: 0,
  reruns_by_name: 1,
  tests_by_name: 2,
  reruns_whole: 0,
  slowest: [{ label: "acceptance-3", secs: 410, runs: 2 }],
};

const FIRST_SENTENCE = "Gate 10m in 3 runs, 1 failed; slowest acceptance-3 6m";

type StageJson = (typeof sampleRecordJson.stages)[number];

/// `sampleRecordJson` with every stage's gates removed, then `gates[i]` set where given.
function recordJson(gates: Record<number, unknown>) {
  const stages = sampleRecordJson.stages.map((stage, index) => {
    const { gates: _dropped, ...rest } = stage as StageJson & { gates?: unknown };
    return index in gates ? { ...rest, gates: gates[index] } : rest;
  });
  return { ...sampleRecordJson, stages };
}

function record(gates: Record<number, unknown>): PlanStats {
  return planStatsSchema.parse(recordJson(gates));
}

function tile(label: string): string {
  const totals = screen.getByRole("group", { name: "Totals" });
  const name = within(totals).getByText(label);
  return name.parentElement?.textContent ?? "";
}

it("gate tile shows the plan total", () => {
  const last = sampleRecordJson.stages.length - 1;
  const lastGates = { ...PINNED_GATES, runs: 1, failed: 0, wall_secs: 300 };
  Object.assign(lastGates, {
    runs_first: 0,
    runs_continued: 0,
    runs_confirming: 0,
    runs_forced: 0,
    runs_answered: 0,
    wait_secs: 0,
    criteria_run: 0,
    criteria_cached: 0,
    criteria_held: 0,
    criteria_answered: 0,
    held_pass_secs: 0,
    reruns_by_name: 0,
    tests_by_name: 0,
    reruns_whole: 0,
    slowest: [],
  });
  render(<PlanKpis record={record({ 0: PINNED_GATES, [last]: lastGates })} />);
  const gate = tile("Gate time");
  expect(gate).toContain("15m");
  expect(gate).toContain("4 runs, 1 failed");
  expect(tile("Stage execution")).toContain("1h 30m");
  cleanup();

  render(<PlanKpis record={record({})} />);
  expect(tile("Gate time")).toContain("no gate runs recorded");
});

it("gates schema is strict and optional", () => {
  expect(planStatsSchema.safeParse(recordJson({})).success).toBe(true);
  expect(planStatsSchema.safeParse(recordJson({ 0: PINNED_GATES })).success).toBe(true);
  const extra = { ...PINNED_GATES, command: "cargo test --manifest-path /home/user/x" };
  expect(planStatsSchema.safeParse(recordJson({ 0: extra })).success).toBe(false);
  const negative = { ...PINNED_GATES, wall_secs: -1 };
  expect(planStatsSchema.safeParse(recordJson({ 0: negative })).success).toBe(false);
});

function stage(gates?: unknown): PlanStageStats {
  return record(gates === undefined ? {} : { 0: gates }).stages[0];
}

function rowTitles(stageId: string): string[] {
  const dialog = screen.getByRole("alertdialog", { name: /Sample plan/ });
  const row = dialog.querySelector(`svg [data-stage="${stageId}"]`);
  expect(row).not.toBeNull();
  return [...(row?.querySelectorAll("title") ?? [])].map((title) => title.textContent ?? "");
}

it("timeline row carries the gate text", () => {
  expect(stageGateText(stage(PINNED_GATES))).toBe(FIRST_SENTENCE);
  expect(stageGateText(stage({ ...PINNED_GATES, failed: 0 }))).toBe(
    "Gate 10m in 3 runs; slowest acceptance-3 6m",
  );
  expect(stageGateText(stage({ ...PINNED_GATES, slowest: [] }))).toBe(
    "Gate 10m in 3 runs, 1 failed",
  );
  expect(stageGateText(stage())).toBeNull();

  render(<PlanOverviewDialog record={record({ 0: PINNED_GATES })} />);
  expect(rowTitles("server")).toContain(FIRST_SENTENCE);
  cleanup();

  const skipped = sampleRecordJson.stages.findIndex((s) => s.status === "skipped");
  render(<PlanOverviewDialog record={record({ [skipped]: PINNED_GATES })} />);
  expect(rowTitles(sampleRecordJson.stages[skipped].id)).toContain(FIRST_SENTENCE);
});
