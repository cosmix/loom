import { z } from "@/api/zod";

const liveWriting = { type: z.literal("live_writing"), path: z.string() };
const uint32 = z.number().int().min(0).max(0xffffffff);
const noticeRangeSchema = z.strictObject({ start: uint32, end: uint32 });
// Unix milliseconds after the merge's BeforeMerge; `before_merge:<ms>` names the version before it.
const mergedAt = z.number().int().min(0);
const noticeKindSchema = z.discriminatedUnion("kind", [
  z.strictObject({ kind: z.literal("claude_changed"), turn: z.string() }),
  z.strictObject({ kind: z.literal("others_changed"), merged_at_ms: mergedAt }),
  z.strictObject({ kind: z.literal("repository_changed"), merged_at_ms: mergedAt }),
  z.strictObject({ kind: z.literal("removed"), moved_to: z.string().nullish() }),
]);

export const writingMessageSchema = z.discriminatedUnion("event", [
  z.strictObject({
    ...liveWriting,
    event: z.literal("status"),
    status: z.enum(["saved", "saving", "cant_write"]),
    reason: z.string().nullish(),
  }),
  z.strictObject({
    ...liveWriting,
    event: z.literal("notice"),
    range: noticeRangeSchema.nullish(),
    notice: noticeKindSchema,
  }),
  z.strictObject({
    ...liveWriting,
    event: z.literal("flash"),
    range: noticeRangeSchema,
    ms: uint32,
  }),
]);
export const writingCommandSchema = z.strictObject({
  ...liveWriting,
  command: z.literal("write_now"),
});
export type WritingMessage = z.infer<typeof writingMessageSchema>;
export type WritingCommand = z.infer<typeof writingCommandSchema>;

export const liveWritingMessageSchema = z
  .looseObject(liveWriting)
  .refine((frame): frame is WritingMessage => writingMessageSchema.safeParse(frame).success);
