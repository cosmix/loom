import { z } from "@/api/zod";
import { personViewSchema } from "./schema-person";

const countSchema = z.number().int().min(0).max(0xffffffff);

export const inboxKindSchema = z.enum([
  "mention",
  "reply",
  "review_request",
  "review_answer",
  "unrequested_answer",
  "role_change",
  "level_change",
  "prompt",
]);

export const inboxPlaceSchema = z.discriminatedUnion("kind", [
  z.strictObject({ kind: z.literal("thread"), doc_path: z.string(), thread: z.string() }),
  z.strictObject({ kind: z.literal("chat"), chat: z.string(), message: z.string() }),
  z.strictObject({ kind: z.literal("review_panel"), doc_path: z.string() }),
  z.strictObject({ kind: z.literal("room"), chat: z.string(), request: z.string() }),
  z.strictObject({ kind: z.literal("feature") }),
  z.strictObject({ kind: z.literal("people") }),
]);

export const inboxWaitingSchema = z.discriminatedUnion("kind", [
  z.strictObject({ kind: z.literal("waiting") }),
  z.strictObject({ kind: z.literal("answered") }),
  z.strictObject({ kind: z.literal("withdrawn") }),
  z.strictObject({ kind: z.literal("answered_by"), person: z.string() }),
  z.strictObject({ kind: z.literal("turn_stopped"), person: z.string() }),
  z.strictObject({ kind: z.literal("turn_ended") }),
]);

export const inboxItemViewSchema = z.strictObject({
  key: z.string(),
  feature: z.string().nullable(),
  kind: inboxKindSchema,
  actor: z.string().nullable(),
  place: inboxPlaceSchema,
  count: countSchema,
  excerpt: z.string(),
  at: z.string(),
  unread: z.boolean(),
  waiting: inboxWaitingSchema.nullable(),
  actor_view: personViewSchema.nullable(),
  feature_name: z.string().nullable(),
  place_label: z.string(),
  waiting_name: z.string().nullable(),
});

// A person's unread mentions in one chat: how many, who wrote them (oldest first) and when the
// newest arrived.
const chatMentionViewSchema = z.strictObject({
  feature: z.string(),
  chat: z.string(),
  title: z.string(),
  count: countSchema,
  authors: z.array(z.string()),
  at: z.string(),
});

export const inboxSummarySchema = z.strictObject({
  unread: countSchema,
  waiting: z.array(inboxItemViewSchema),
  per_feature: z.array(z.strictObject({ feature: z.string(), unread: countSchema })),
  chat_mentions: z.array(chatMentionViewSchema),
});

const inbox = { type: z.literal("inbox") };
export const inboxMessageSchema = z.discriminatedUnion("event", [
  z.strictObject({ ...inbox, event: z.literal("summary"), ...inboxSummarySchema.shape }),
  z.strictObject({ ...inbox, event: z.literal("changed"), feature: z.string() }),
]);
export type InboxMessage = z.infer<typeof inboxMessageSchema>;
export const inboxMessageOption = z
  .looseObject(inbox)
  .refine((frame): frame is InboxMessage => inboxMessageSchema.safeParse(frame).success);

// The newest items, how many there are in all, and the server's summary of the whole list.
export const inboxViewSchema = z.strictObject({
  items: z.array(inboxItemViewSchema),
  total: countSchema,
  summary: inboxSummarySchema,
  read_period_days: countSchema,
});

export const seenViewSchema = z.strictObject({
  changed: z.array(
    z.strictObject({
      doc_key: z.string(),
      doc_path: z.string(),
      from: z.string().nullable(),
      to: z.string().nullable(),
    }),
  ),
});

export const inboxOkSchema = z.strictObject({ ok: z.literal(true) });
export const inboxReadBodySchema = z.strictObject({ keys: z.array(z.string()), read: z.boolean() });
export const seenBodySchema = z.strictObject({
  feature: z.string(),
  doc_path: z.string(),
  version: z.string().nullable(),
});
export const inboxEmptyBodySchema = z.strictObject({});

export type InboxItemView = z.infer<typeof inboxItemViewSchema>;
export type InboxSummary = z.infer<typeof inboxSummarySchema>;
/** The summary without its chat mentions: what the inbox list and the badges read. */
export type InboxCounts = Omit<InboxSummary, "chat_mentions">;
export type InboxView = z.infer<typeof inboxViewSchema>;
export type SeenView = z.infer<typeof seenViewSchema>;
