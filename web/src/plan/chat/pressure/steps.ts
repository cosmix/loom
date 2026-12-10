import type {
  PressureEnd,
  PressureRunView,
  PressureStepKind,
  PressureStepView,
} from "@/plan/api/schema-pressure";

const STEP_LABELS: Record<PressureStepKind, string> = {
  claude_pressure: "/pressure",
  codex: "Codex",
  claude_address: "/address",
};

export function stepLabel(kind: PressureStepKind): string {
  return STEP_LABELS[kind];
}

/** The step an end names, by its label; the wire sends a free string, shown as sent when unknown. */
function endStepLabel(step: string): string {
  return step in STEP_LABELS ? STEP_LABELS[step as PressureStepKind] : step;
}

export function stepForSession(
  run: PressureRunView | null,
  sessionId: string,
): PressureStepView | null {
  return run?.steps.find((step) => step.session_id === sessionId) ?? null;
}

export function codexRunsAlone(run: PressureRunView | null): boolean {
  // The server lists a running codex step beside the Claude /pressure step; only run.step
  // switches to "codex" once the Claude half of the round has finished.
  return run !== null && run.ended === null && run.step === "codex";
}

// The wire end has no timestamp: use the last step that ended, else the moment the end arrived.
export function runEndMs(run: PressureRunView, arrivedMs: number): number {
  return run.steps.findLast((step) => step.ended_ms !== null)?.ended_ms ?? arrivedMs;
}

/** What a stopped run leaves behind, under the words that say who stopped it. */
const STOPPED_NOTE = "The plan keeps the edits made so far, and no record is written.";

/** How the run ended, in a few words, and the line under them: the record, the reason, the note. */
export function endWords(end: PressureEnd): { title: string; detail: string | null } {
  switch (end.kind) {
    case "recorded":
      return { title: "Logged in the plan", detail: end.line };
    case "stopped":
      return { title: `Stopped by ${end.by ?? "the server"}`, detail: STOPPED_NOTE };
    case "failed":
      return {
        title: end.step ? `${endStepLabel(end.step)} failed` : "The run failed",
        detail: end.reason,
      };
    case "interrupted":
      return { title: "Interrupted", detail: end.reason ?? STOPPED_NOTE };
  }
}

/** A round is /pressure, Codex and /address; a Claude-only run's round is /pressure alone. */
function stepsPerRound(run: PressureRunView): number {
  return run.codex ? 3 : 1;
}

/** The plan's file name, the way a run names its plan. */
export function planFileName(plan: string): string {
  return plan.split("/").at(-1) ?? plan;
}

/** Counted work: the steps that stopped running out of every step the rounds will run. */
export function pressureProgress(run: PressureRunView): { done: number; total: number } {
  const total = Math.max(1, run.rounds * stepsPerRound(run));
  const done = Math.min(total, run.steps.filter((step) => step.state !== "running").length);
  return { done, total };
}
