import { z } from "@/api/zod";

// A stage's verification host-job statistics (`GateStats` in loom/src/plan_stats/record.rs).
// Criteria are identified by label only: command text never enters the record.
const count = z.number().int().nonnegative();

export const gateCriterionSchema = z
  .object({ label: z.string(), secs: count, runs: count })
  .strict();

export const gateStatsSchema = z
  .object({
    runs: count,
    failed: count,
    wall_secs: count,
    runs_first: count,
    runs_continued: count,
    runs_confirming: count,
    runs_forced: count,
    runs_answered: count,
    wait_secs: count,
    criteria_run: count,
    criteria_cached: count,
    criteria_held: count,
    criteria_answered: count,
    held_pass_secs: count,
    reruns_by_name: count,
    tests_by_name: count,
    reruns_whole: count,
    reruns_unproven: count.optional(),
    slowest: z.array(gateCriterionSchema),
  })
  .strict();
