import { z } from "@/api/zod";

export const presenceEntrySchema = z.strictObject({
  public_id: z.string(),
  name: z.string(),
  holder: z.boolean(),
  away: z.boolean(),
  reading: z.string().nullable(),
  tabs: z.number().int().min(0).max(4294967295),
});
export const presenceListSchema = z.strictObject({ entries: z.array(presenceEntrySchema) });
export const holderViewSchema = z.strictObject({
  public_id: z.string(),
  name: z.string(),
  away_since: z.string().nullable(),
  frees_at: z.string().nullable(),
});
export const authoringViewSchema = z.strictObject({ holder: holderViewSchema.nullable() });

const livePresence = { type: z.literal("live_presence") };
const uint16 = z.number().int().min(0).max(0xffff);
const locationSchema = z.discriminatedUnion("kind", [
  z.strictObject({ kind: z.literal("page"), label: z.string() }),
  z.strictObject({
    kind: z.literal("document"),
    path: z.string(),
    editing: z.boolean(),
    summary: z.boolean().optional(),
    // The chat panel is open beside this document.
    chat: z.strictObject({ id: z.string(), name: z.string() }).optional(),
  }),
  z.strictObject({ kind: z.literal("chat"), id: z.string(), name: z.string() }),
]);
/**
 * A person's colour: the hue, the lightness step (0 darkest, 2 lightest) and the chroma step (0
 * lower, 1 higher). The server omits a step that is the default one (`l` 1, `c` 1).
 */
export const colourSchema = z.strictObject({
  hue: z.number().int().min(0).max(359),
  l: z.number().int().min(0).max(2).optional(),
  c: z.number().int().min(0).max(1).optional(),
});
export type Colour = z.infer<typeof colourSchema>;

const entrySchema = z.strictObject({
  person: z.string(),
  colour: colourSchema,
  location: locationSchema,
  away: z.boolean(),
  name: z.string(),
  avatar: z.string().optional(),
  role: z.enum(["viewer", "commenter", "editor", "owner"]),
  slot: uint16,
  sharing: z.boolean(),
  away_since_ms: z.number().int().min(0).optional(),
  claude: z.boolean(),
});

export const presenceCommandSchema = z.discriminatedUnion("command", [
  z.strictObject({
    ...livePresence,
    command: z.literal("here"),
    feature: z.string(),
    location: locationSchema,
    hidden: z.boolean(),
    input: z.boolean(),
  }),
  z.strictObject({ ...livePresence, command: z.literal("leave") }),
  z.strictObject({ ...livePresence, command: z.literal("anchor"), id: uint16, key: z.string() }),
  z.strictObject({ ...livePresence, command: z.literal("share_pointer"), on: z.boolean() }),
  z.strictObject({ ...livePresence, command: z.literal("follow"), target: z.string().nullable() }),
]);

/** A person following you: the id the roster names them by, and their name (blank until chosen). */
const followerSchema = z.strictObject({ person: z.string(), name: z.string() });

export const livePresenceMessageSchema = z.discriminatedUnion("event", [
  z.strictObject({
    ...livePresence,
    event: z.literal("presence_list"),
    feature: z.string(),
    entries: z.array(entrySchema),
  }),
  z.strictObject({
    ...livePresence,
    event: z.literal("anchors"),
    feature: z.string(),
    anchors: z.array(z.tuple([uint16, z.string()])),
  }),
  z.strictObject({
    ...livePresence,
    event: z.literal("following"),
    feature: z.string(),
    followers: z.array(followerSchema),
  }),
  z.strictObject({
    ...livePresence,
    event: z.literal("follow"),
    feature: z.string(),
    target: z.string().nullable(),
  }),
  z.strictObject({
    ...livePresence,
    event: z.literal("follow_moved"),
    feature: z.string(),
    target: z.string(),
    to_feature: z.string(),
  }),
]);

export type LiveLocation = z.infer<typeof locationSchema>;
export type LiveFollower = z.infer<typeof followerSchema>;
export type LivePresenceEntry = z.infer<typeof entrySchema>;
export type PresenceCommand = z.infer<typeof presenceCommandSchema>;
export type LivePresenceMessage = z.infer<typeof livePresenceMessageSchema>;

export const livePresenceMessageOption = z
  .looseObject(livePresence)
  .refine(
    (frame): frame is LivePresenceMessage => livePresenceMessageSchema.safeParse(frame).success,
  );
export const livePresenceCommandOption = z
  .looseObject(livePresence)
  .refine((frame): frame is PresenceCommand => presenceCommandSchema.safeParse(frame).success);
