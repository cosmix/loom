import { expect, it } from "vitest";

import { finishedRound, railRun, railStep } from "./pressure-test-harness";
import {
  editedPaths,
  lastFinishedClaude,
  latestWrittenReview,
  previousTook,
  railRounds,
  rowText,
  skippedText,
  willText,
} from "./rail-model";

it("gives a live run a place for every round: the current one open, the next one ahead", () => {
  const run = railRun([railStep(1, "claude_pressure", "running"), railStep(1, "codex", "running")]);

  const [first, second, ...rest] = railRounds(run);

  expect(rest).toEqual([]);
  expect(first).toMatchObject({ shape: "open", round: 1, tookMs: null });
  expect(first.shape !== "ahead" && first.address).toEqual({
    round: 1,
    kind: "claude_address",
    state: "queued",
  });
  expect(second).toEqual({ shape: "ahead", round: 2, estimateMs: null });
});

it("folds a round that is over and hands what it took to the round ahead", () => {
  const run = railRun([...finishedRound(1, "Folded in."), railStep(2, "codex", "running")], {
    rounds: 3,
  });

  const rounds = railRounds(run);

  expect(rounds.map((round) => round.shape)).toEqual(["folded", "open", "ahead"]);
  expect(rounds[0]).toMatchObject({ tookMs: 75_000 });
  // Round 2 has not finished, so round 3 has no measure yet.
  expect(rounds[2]).toEqual({ shape: "ahead", round: 3, estimateMs: null });
});

it("keeps the last round open after it finished, and queues nothing once the run ended", () => {
  const steps = [...finishedRound(1, "One."), ...finishedRound(2, "Two.")];
  const recorded = railRun(steps, {
    ended: { kind: "recorded", by: null, step: null, reason: null, line: "logged" },
  });
  expect(railRounds(recorded).map((round) => round.shape)).toEqual(["folded", "open"]);

  const stopped = railRun([railStep(1, "claude_pressure", "stopped")], {
    ended: { kind: "stopped", by: "Ada", step: null, reason: null, line: null },
  });
  const [only, ...later] = railRounds(stopped);
  expect(later).toEqual([]);
  expect(only).toMatchObject({ shape: "open", second: null, address: null });
});

it("caps the rounds it queues when the count in a snapshot is malformed", () => {
  const run = railRun([railStep(1, "claude_pressure", "running")], { rounds: 5000 });
  expect(railRounds(run)).toHaveLength(10);
});

it("estimates a step from the same step a round earlier, and only from one that finished", () => {
  const run = railRun([...finishedRound(1, "One."), railStep(2, "claude_pressure", "running")]);

  expect(previousTook(run, { round: 2, kind: "claude_address", state: "queued" })).toBe(25_000);
  expect(previousTook(run, railStep(2, "codex", "running"))).toBe(50_000);
  expect(previousTook(run, railStep(1, "codex", "running"))).toBeNull();

  const failed = railRun([railStep(1, "codex", "failed"), railStep(2, "codex", "running")]);
  expect(previousTook(failed, failed.steps[1]!)).toBeNull();
});

it("names the last finished Claude step and the review the report file holds, in run order", () => {
  const [review, codex, address] = finishedRound(1, "One.");
  const later = railStep(2, "claude_pressure", "done");
  const written = { ...codex!.codex!, report_path: "doc/plans/codex-PLAN-example.md" };
  const secondCodex = railStep(2, "codex", "done", { codex: written });
  // The wire lists steps as they started; the order here is deliberately not that.
  const run = railRun([later, secondCodex, address!, { ...codex!, codex: written }, review!]);

  expect(lastFinishedClaude(run)).toBe(later);
  expect(latestWrittenReview(run, "codex")).toBe(secondCodex);
  expect(lastFinishedClaude(railRun([railStep(1, "codex", "done")]))).toBeNull();
});

it("lists every edited path once, in the order first seen, passing over stops that did not run", () => {
  const steps = [
    railStep(1, "claude_pressure", "done", { edits: ["a.md", "b.md"] }),
    null,
    { round: 1, kind: "codex", state: "queued" } as const,
    railStep(1, "claude_address", "done", { edits: ["b.md", "c.md", "a.md"] }),
  ];
  expect(editedPaths(steps)).toEqual(["a.md", "b.md", "c.md"]);
});

it("draws an agy stop beside Codex when both run, and none when agy is off", () => {
  const steps = [railStep(1, "claude_pressure", "running"), railStep(1, "agy", "running")];
  const both = railRounds(railRun(steps, { agy: true }))[0]!;
  if (both.shape === "ahead") throw new Error("round 1 is ahead");
  expect(both.second).toEqual({ round: 1, kind: "codex", state: "queued" });
  expect(both.agy).toMatchObject({ kind: "agy", state: "running" });
  expect(both.address).toEqual({ round: 1, kind: "claude_address", state: "queued" });

  const codexOnly = railRounds(railRun(steps.slice(0, 1)))[0]!;
  expect(codexOnly).toMatchObject({ agy: null });
});

it("closes an agy-only round with its address step and reads the agy review", () => {
  const steps = [
    railStep(1, "claude_pressure", "done"),
    railStep(1, "agy", "done"),
    railStep(1, "claude_address", "done"),
  ];
  const run = railRun(steps, { codex: false, agy: true, round: 2 });
  expect(railRounds(run)[0]).toMatchObject({ shape: "folded", tookMs: 1000, second: null });
  expect(latestWrittenReview(run, "agy")).toBe(steps[1]);
  expect(latestWrittenReview(run, "codex")).toBeNull();
  expect(lastFinishedClaude(run)).toBe(steps[2]);
});

it("words the address and skipped rows by the reviewers the run has", () => {
  const codexOnly = railRun([]);
  const agyOnly = railRun([], { codex: false, agy: true });
  const both = railRun([], { agy: true });
  expect(rowText(codexOnly, "claude_address")).toBe("Claude addresses both reviews");
  expect(rowText(agyOnly, "claude_address")).toBe("Claude addresses both reviews");
  expect(rowText(both, "claude_address")).toBe("Claude addresses the three reviews");
  expect(willText(both, "claude_address")).toBe("Folds the three reviews into the plan.");
  expect(willText(codexOnly, "agy")).toBe("On its own, read-only.");
  expect(skippedText(codexOnly)).toBe("Skipped: Codex wrote no review");
  expect(skippedText(agyOnly)).toBe("Skipped: Agy wrote no review");
  expect(skippedText(both)).toBe("Skipped: no reviewer wrote a review");
});
