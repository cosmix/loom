import type {
  PressureRunView,
  PressureStepKind,
  PressureStepView,
} from "@/plan/api/schema-pressure";

/** A step the run has not started: it holds a place on the rail. */
export type QueuedStop = { round: number; kind: PressureStepKind; state: "queued" };
export type RailStop = PressureStepView | QueuedStop;

/**
 * A round on the rail. `ahead` is a round not yet started, one stop; `folded` is a round that is
 * over, one stop that opens into its steps; `open` is drawn step by step. A stop is null when the
 * run ended before the step started, or when the run has no such step (no Codex, no agy, and no
 * address step without a reviewer).
 */
export type RailRound =
  | { shape: "ahead"; round: number; estimateMs: number | null }
  | {
      shape: "folded" | "open";
      round: number;
      review: RailStop | null;
      second: RailStop | null;
      agy: RailStop | null;
      address: RailStop | null;
      tookMs: number | null;
    };

export const ROW_TEXT: Record<PressureStepKind, string> = {
  claude_pressure: "Claude reviews the plan",
  codex: "Codex reviews the plan",
  agy: "Agy reviews the plan",
  claude_address: "Claude addresses both reviews",
};
/** What a step still ahead will do, under its name. */
export const WILL_TEXT: Record<PressureStepKind, string> = {
  claude_pressure: "With a team, against the code.",
  codex: "On its own, in the background.",
  agy: "On its own, read-only.",
  claude_address: "Folds both reviews into the plan.",
};
/** The reviewers of a run: which of Codex and agy it runs. */
function reviewerNames(run: PressureRunView): string[] {
  return [run.codex ? "Codex" : null, run.agy ? "Agy" : null].filter((name) => name !== null);
}

/** The row of a step: the address step names the reviews the run has. */
export function rowText(run: PressureRunView, kind: PressureStepKind): string {
  if (kind === "claude_address" && run.codex && run.agy)
    return "Claude addresses the three reviews";
  return ROW_TEXT[kind];
}

/** What a step ahead will do, under its name; the address step counts the run's reviews. */
export function willText(run: PressureRunView, kind: PressureStepKind): string {
  if (kind === "claude_address" && run.codex && run.agy) {
    return "Folds the three reviews into the plan.";
  }
  return WILL_TEXT[kind];
}

/** The whole row of an address step that did not run. */
export function skippedText(run: PressureRunView): string {
  const names = reviewerNames(run);
  return names.length === 2
    ? "Skipped: no reviewer wrote a review"
    : `Skipped: ${names[0] ?? "Codex"} wrote no review`;
}
export const RECORD_TEXT = "Log the run at the end of the plan";

// The server accepts 1 to 10 rounds (the form offers 1 to 3); the cap keeps a malformed count in
// a snapshot from queuing stops without end.
const MAX_QUEUED_ROUNDS = 10;

export function isQueued(stop: RailStop): stop is QueuedStop {
  return stop.state === "queued";
}

function stopOf(
  run: PressureRunView,
  steps: PressureStepView[],
  round: number,
  kind: PressureStepKind,
): RailStop | null {
  // A run without a reviewer has no address step; a reviewer that is off has no stop.
  if (kind === "codex" && !run.codex) return null;
  if (kind === "agy" && !run.agy) return null;
  if (kind === "claude_address" && !run.codex && !run.agy) return null;
  const live = run.ended === null;
  const found = steps.findLast((step) => step.kind === kind);
  return found ?? (live ? { round, kind, state: "queued" } : null);
}

/**
 * From the round's first start to the end of its closing step: the address step, done or skipped,
 * or the review of a Claude-only run. Null until that step has ended.
 */
function roundTook(steps: PressureStepView[], reviewed: boolean): number | null {
  const last = reviewed ? "claude_address" : "claude_pressure";
  const closing = steps.findLast((step) => step.kind === last);
  if (!closing || (closing.state !== "done" && closing.state !== "skipped")) return null;
  // A skipped step has no work of its own: the round ended with the last step that did.
  const ends = closing.state === "done" ? [closing] : steps;
  const ended = ends.flatMap((step) => step.ended_ms ?? []);
  if (ended.length === 0) return null;
  const started = Math.min(...steps.map((step) => step.started_ms));
  return Math.max(0, Math.max(...ended) - started);
}

/**
 * The run's rounds in order. While the run is live every round it will take has a place: the
 * current one with a queued stop for each step not started, a later one as a single stop with
 * what the round before it took. An ended run shows only what ran.
 */
export function railRounds(run: PressureRunView): RailRound[] {
  const live = run.ended === null;
  const numbers = new Set(run.steps.map((step) => step.round));
  if (live) {
    const last = Math.min(run.rounds, MAX_QUEUED_ROUNDS);
    for (let round = run.round; round <= last; round += 1) numbers.add(round);
  }
  const rounds: RailRound[] = [];
  let before: number | null = null;
  for (const round of [...numbers].sort((left, right) => left - right)) {
    const steps = run.steps.filter((step) => step.round === round);
    const tookMs = roundTook(steps, run.codex || run.agy);
    if (steps.length === 0 && round !== run.round) {
      rounds.push({ shape: "ahead", round, estimateMs: before });
    } else {
      rounds.push({
        shape: tookMs !== null && round < run.round ? "folded" : "open",
        round,
        review: stopOf(run, steps, round, "claude_pressure"),
        second: stopOf(run, steps, round, "codex"),
        agy: stopOf(run, steps, round, "agy"),
        address: stopOf(run, steps, round, "claude_address"),
        tookMs,
      });
    }
    before = tookMs;
  }
  return rounds;
}

/**
 * How long the same step took a round earlier: the one estimate the client can make. Round 1 has
 * none, and a step that did not finish is no measure.
 */
export function previousTook(run: PressureRunView, stop: RailStop): number | null {
  const before = run.steps.find(
    (step) => step.kind === stop.kind && step.round === stop.round - 1 && step.state === "done",
  );
  if (!before || before.ended_ms === null) return null;
  return Math.max(0, before.ended_ms - before.started_ms);
}

/** The run's steps in the order they run: by round, the reviews before the address step. */
function inRunOrder(run: PressureRunView): PressureStepView[] {
  const place = (step: PressureStepView) =>
    step.round * 2 + (step.kind === "claude_address" ? 1 : 0);
  return [...run.steps].sort((left, right) => place(left) - place(right));
}

/** The last Claude step that finished: its reply is the one shown whole. */
export function lastFinishedClaude(run: PressureRunView): PressureStepView | null {
  const finished = (step: PressureStepView) =>
    step.state === "done" && step.kind !== "codex" && step.kind !== "agy";
  return inRunOrder(run).findLast(finished) ?? null;
}

/**
 * The step of `kind` (a reviewer) whose review the report file holds now. Every round writes the
 * same file, so an earlier round's review is gone once a later one is written.
 */
export function latestWrittenReview(
  run: PressureRunView,
  kind: "codex" | "agy",
): PressureStepView | null {
  const written = (step: PressureStepView) =>
    step.kind === kind && (step.codex ?? step.agy)?.state === "review_written";
  return inRunOrder(run).findLast(written) ?? null;
}

/** Every path the run's steps edited, once each, in the order first seen. */
export function editedPaths(steps: readonly (RailStop | null)[]): string[] {
  const paths = steps.flatMap((step) => (step && !isQueued(step) ? step.edits : []));
  return [...new Set(paths)];
}
