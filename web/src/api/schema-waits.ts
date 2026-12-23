import { z } from "@/api/zod";

// A run's wait and shift totals (`WaitStats` in loom/src/plan_stats/record.rs) and the
// count of native units whose children reported no tokens.
const count = z.number().int().nonnegative();
const waitSumSchema = z.object({ secs: count, count }).strict();
const providerWaitsSchema = z
  .object({
    behind_limit: waitSumSchema,
    behind_ceiling: waitSumSchema,
    shifted_leading: count,
    shifted_no_room: count,
    shifted_unavailable: count,
  })
  .strict();

export const waitStatsSchema = z
  .object({
    stages: waitSumSchema,
    claude: providerWaitsSchema,
    codex: providerWaitsSchema,
    agy: providerWaitsSchema,
  })
  .strict();

// The two optional record fields as one shape, so `schema.ts` takes one line for both.
export const waitFieldsShape = {
  waits: waitStatsSchema.optional(),
  native_children_unreported: count.optional(),
};
