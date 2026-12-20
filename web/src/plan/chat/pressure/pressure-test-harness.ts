import type {
  PressureRunView,
  PressureStepKind,
  PressureStepView,
} from "@/plan/api/schema-pressure";
import { planSocketAtom } from "@/plan/state/atoms";
import type { Store } from "@/state/store";
import { fakePlanSocket } from "@/test/fake-plan-socket";

export function socketHarness(store: Store) {
  const fake = fakePlanSocket();
  store.set(planSocketAtom, fake.socket);
  return {
    receive: (view: PressureRunView) => fake.receive({ type: "pressure_run", ...view }),
    resync: fake.resync,
    optionsChanged: () => fake.receive({ type: "pressure_options_changed" }),
  };
}

type StepState = PressureStepView["state"];

/** A step of `round`, one second long from `startMs`; a running one has no end. */
export function railStep(
  round: number,
  kind: PressureStepKind,
  state: StepState = "done",
  more: Partial<PressureStepView> = {},
): PressureStepView {
  const codex = kind === "codex";
  const agy = kind === "agy";
  return {
    round,
    kind,
    session_id: codex || agy ? null : `session-${round}-${kind}`,
    model: codex ? "gpt-6.1-terra" : agy ? "gemini-4-carbon" : "opus",
    effort: "high",
    state,
    started_ms: 1000,
    ended_ms: state === "running" ? null : 2000,
    tokens: null,
    codex: codex
      ? {
          model: "gpt-6.1-terra",
          state:
            state === "running" ? "running" : state === "done" ? "review_written" : "no_review",
          report_path: null,
          log_tail: null,
        }
      : null,
    agy: agy
      ? {
          model: "gemini-4-carbon",
          state:
            state === "running" ? "running" : state === "done" ? "review_written" : "no_review",
          report_path: null,
          error: null,
        }
      : null,
    edits: [],
    reply: null,
    ...more,
  };
}

/** A live run of `rounds` on `round`, with the steps given. */
export function railRun(
  steps: PressureStepView[],
  more: Partial<PressureRunView> = {},
): PressureRunView {
  return {
    plan: "doc/plans/PLAN-example.md",
    rounds: 2,
    round: Math.max(1, ...steps.map((step) => step.round)),
    step: steps.at(-1)?.kind ?? "claude_pressure",
    started_ms: 1000,
    tokens_total: 0,
    steps,
    ended: null,
    codex: true,
    agy: false,
    ...more,
  };
}

/** A whole round that finished: both reviews, then the address step with `reply`. */
export function finishedRound(round: number, reply: string): PressureStepView[] {
  const start = round * 100_000;
  return [
    railStep(round, "claude_pressure", "done", { started_ms: start, ended_ms: start + 30_000 }),
    railStep(round, "codex", "done", { started_ms: start, ended_ms: start + 50_000 }),
    railStep(round, "claude_address", "done", {
      started_ms: start + 50_000,
      ended_ms: start + 75_000,
      reply,
      edits: ["doc/plans/PLAN-example.md"],
      tokens: { input: 1000, cache_write: 0, cache_read: 0, output: 500 },
    }),
  ];
}
