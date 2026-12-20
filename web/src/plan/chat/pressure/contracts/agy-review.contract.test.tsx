import { expect, it } from "vitest";

import runFixture from "@/plan/api/fixtures/pressure-run.json";
import { pressureRunSchema } from "@/plan/api/schema-pressure";

import { railRounds } from "../rail-model";
import { pressureProgress } from "../steps";

// One top-level it() per contract carrying the whole contract name: vitest joins describe and it
// with " > ", so loom's space-joined -t filter would select nothing under a describe block.
it("an agy-only run draws the agy and address stops and counts them", () => {
  const [pressure] = runFixture.steps;
  const review = {
    ...pressure,
    round: 1,
    kind: "claude_pressure",
    state: "running",
    ended_ms: null,
    tokens: null,
    reply: null,
    agy: null,
  };
  const raw = {
    ...runFixture,
    rounds: 1,
    round: 1,
    codex: false,
    agy: true,
    step: "claude_pressure",
    ended: null,
    steps: [review],
  };

  const parsed = pressureRunSchema.safeParse(raw);
  expect(parsed.error).toBeUndefined();
  if (!parsed.success) throw new Error("the agy-only run did not parse");
  const run = parsed.data;
  expect(run.agy).toBe(true);

  const rounds = railRounds(run);
  expect(rounds).toHaveLength(1);
  const [first] = rounds;
  if (first === undefined || first.shape !== "open") throw new Error("round 1 is not open");
  expect(first.second).toBeNull();
  expect(first.agy).toEqual({ round: 1, kind: "agy", state: "queued" });
  expect(first.address).toEqual({ round: 1, kind: "claude_address", state: "queued" });

  expect(pressureProgress(run).total).toBe(3);
  expect(pressureProgress({ ...run, codex: true }).total).toBe(4);
});
