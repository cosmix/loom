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
    criteria_run: count,
    criteria_cached: count,
    criteria_kept: count,
    slowest: z.array(gateCriterionSchema),
  })
  .strict();
