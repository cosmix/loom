import { expect, it } from "vitest";

import fixture from "@/plan/api/fixtures/pressure-run.json";
import {
  pressureRunSchema,
  type PressureEnd,
  type PressureStepKind,
  type PressureStepView,
} from "@/plan/api/schema-pressure";

import { railRun, railStep } from "./pressure-test-harness";
import {
  reviewerRunsAlone,
  endWords,
  pressureProgress,
  runEndMs,
  stepForSession,
  stepLabel,
} from "./steps";

const run = pressureRunSchema.parse(fixture);
const codex = run.steps[1]!;
const ended: PressureEnd = { kind: "recorded", by: null, step: null, reason: null, line: null };

it.each<[PressureStepKind, string]>([
  ["claude_pressure", "/pressure"],
  ["codex", "Codex"],
  ["agy", "Agy"],
  ["claude_address", "/address"],
])("labels %s as %s", (kind, label) => {
  expect(stepLabel(kind)).toBe(label);
});

it("finds the step belonging to a Claude session", () => {
  expect(stepForSession(run, "session-1")).toBe(run.steps[0]);
});

it("finds a later session by ID rather than by the run's current step", () => {
  const address: PressureStepView = {
    ...codex,
    kind: "claude_address",
    session_id: "session-2",
    codex: null,
  };

  expect(stepForSession({ ...run, steps: [...run.steps, address] }, "session-2")).toBe(address);
});

it("returns null when there is no run or no matching session", () => {
  expect(stepForSession(null, "session-1")).toBeNull();
  expect(stepForSession(run, "missing")).toBeNull();
  expect(stepForSession({ ...run, steps: [] }, "session-1")).toBeNull();
});

it("reports Codex alone when the ongoing run's current step is codex", () => {
  expect(run.step).toBe("codex");
  expect(reviewerRunsAlone(run)).toBe("codex");
});

it("does not report Codex alone while Claude /pressure runs beside a running Codex step", () => {
  const claude: PressureStepView = { ...run.steps[0]!, state: "running", ended_ms: null };

  expect(reviewerRunsAlone({ ...run, step: "claude_pressure", steps: [claude, codex] })).toBe(null);
});

it.each<PressureStepKind>(["claude_pressure", "claude_address"])(
  "does not report Codex alone when the run's current step is %s",
  (step) => {
    const latest: PressureStepView = { ...codex, kind: step, session_id: "next", codex: null };

    expect(reviewerRunsAlone({ ...run, step, steps: [...run.steps, latest] })).toBe(null);
  },
);

it.each<PressureEnd["kind"]>(["recorded", "stopped", "failed", "interrupted"])(
  "does not report Codex alone when the run ended as %s",
  (kind) => {
    expect(reviewerRunsAlone({ ...run, ended: { ...ended, kind } })).toBe(null);
  },
);

it("does not report Codex alone without a run", () => {
  expect(reviewerRunsAlone(null)).toBe(null);
});

it("reports Agy alone when the run's current step is agy, and neither once it ended", () => {
  const agyRun: typeof run = { ...run, agy: true, step: "agy" };
  expect(reviewerRunsAlone(agyRun)).toBe("agy");
  expect(reviewerRunsAlone({ ...agyRun, ended: { ...ended, kind: "stopped" } })).toBeNull();
});

it("counts three steps a round for one reviewer and four for both", () => {
  expect(pressureProgress({ ...run, rounds: 1, codex: false, agy: true }).total).toBe(3);
  expect(pressureProgress({ ...run, rounds: 1, codex: true, agy: true }).total).toBe(4);
  expect(pressureProgress({ ...run, rounds: 1, codex: false, agy: false }).total).toBe(1);
});

it("ends the run at the last step that has an end timestamp", () => {
  const first: PressureStepView = { ...codex, ended_ms: 31_000 };
  const trailing: PressureStepView = { ...codex, ended_ms: null };

  expect(runEndMs({ ...run, steps: [first, trailing] }, 99_000)).toBe(31_000);
  expect(runEndMs({ ...run, steps: [{ ...first, ended_ms: 5_000 }, first] }, 99_000)).toBe(31_000);
});

it("ends the run at the arrival time when no step has ended", () => {
  const open: PressureStepView = { ...codex, ended_ms: null };

  expect(runEndMs({ ...run, steps: [open, open] }, 99_000)).toBe(99_000);
  expect(runEndMs({ ...run, steps: [] }, 99_000)).toBe(99_000);
});

it.each<[PressureEnd, string, string | null]>([
  [ended, "Logged in the plan", null],
  [{ ...ended, line: "2026-12-04 · 2 rounds" }, "Logged in the plan", "2026-12-04 · 2 rounds"],
  [
    { ...ended, kind: "stopped", by: "Dana" },
    "Stopped by Dana",
    "The plan keeps the edits made so far, and no record is written.",
  ],
  [{ ...ended, kind: "stopped" }, "Stopped by the server", expect.any(String)],
  [
    { ...ended, kind: "failed", step: "codex", reason: "Process exited" },
    "Codex failed",
    "Process exited",
  ],
  [{ ...ended, kind: "failed", step: "claude_address" }, "/address failed", null],
  [{ ...ended, kind: "failed", step: "other" }, "other failed", null],
  [{ ...ended, kind: "failed" }, "The run failed", null],
  [
    { ...ended, kind: "interrupted", reason: "Server restarted" },
    "Interrupted",
    "Server restarted",
  ],
  [{ ...ended, kind: "interrupted" }, "Interrupted", expect.any(String)],
])("words the end %j", (end, title, detail) => {
  expect(endWords(end)).toEqual({ title, detail });
});

it("counts one step a round for a Claude-only run", () => {
  const steps = [railStep(1, "claude_pressure"), railStep(2, "claude_pressure")];
  expect(pressureProgress(railRun(steps, { codex: false }))).toEqual({ done: 2, total: 2 });
});
