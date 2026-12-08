import { z } from "@/api/zod";
import {
  anyAttachmentInputSchema,
  attachmentInputSchema,
  attachmentSchema,
  chatDeltaSchema,
  chatSnapshotSchema,
  permissionItemSchema,
  turnSchema,
} from "./schema-chat";
import { personViewSchema } from "./schema-person";

export const roomStateSchema = z.enum([
  "starting",
  "idle",
  "working",
  "needs_answer",
  "wrapping_up",
  "ended",
  "stopped",
]);
/** The latest thing said in a chat: a person's message, or Claude's final reply of a turn. */
export const lastMessageSchema = z.strictObject({
  author: personViewSchema.nullable(),
  by_claude: z.boolean(),
  /** One plain line, cut at 140 characters; empty for a message of attachments only. */
  excerpt: z.string(),
  /** The first attachment's kind, to say what was sent when there are no words. */
  attachment: z.enum(["source", "summary", "file", "findings"]).nullable(),
  at: z.string(),
});
export const chatRowSchema = z.strictObject({
  id: z.string(),
  feature: z.string(),
  name: z.string(),
  offer: z.string().nullable(),
  state: roomStateSchema,
  people: z.array(personViewSchema),
  started_by: personViewSchema,
  started_at: z.string(),
  last_message_at: z.string().nullable(),
  last_message: lastMessageSchema.nullable(),
  ended_by: personViewSchema.nullable(),
  ended_at: z.string().nullable(),
});
export const messageStateSchema = z.enum([
  "posted",
  "queued",
  "waiting_for_claude",
  "delivered",
  "withdrawn",
  "returned",
]);

const chat = { chat: z.string() };

export const messageViewSchema = z.strictObject({
  ...chat,
  id: z.string(),
  seq: z.number().int(),
  author: personViewSchema,
  text: z.string(),
  attachments: z.array(z.lazy(() => attachmentSchema)),
  to_claude: z.boolean(),
  note: z.string().nullable(),
  state: messageStateSchema,
  turn: z.string().nullable(),
  at: z.string(),
});
export const turnViewSchema = z.strictObject({
  id: z.string(),
  asker: personViewSchema,
  message: z.string(),
  outcome: z.enum(["running", "finished", "stopped", "interrupted_by_restart", "failed"]),
  stopped_by: personViewSchema.nullable(),
  turn_key: z.string().nullable(),
  turn: z.lazy(() => turnSchema),
});
export const queuedViewSchema = z.strictObject({
  id: z.string(),
  author: personViewSchema,
  first_line: z.string(),
  waiting_for_claude: z.boolean(),
});
export const promptViewSchema = z.strictObject({
  ...chat,
  request_id: z.string(),
  turn: z.string(),
  asker: personViewSchema,
  card: z.lazy(() => permissionItemSchema),
  answer: z.enum(["allowed", "denied", "stopped", "withdrawn", "timeout", "turn_ended"]).nullable(),
  answered_by: personViewSchema.nullable(),
  note: z.string().nullable(),
});
export const returnedTextSchema = z.strictObject({
  person: z.string(),
  message: z.string(),
  text: z.string(),
});
export const roomSnapshotSchema = z.strictObject({
  chat: chatRowSchema,
  messages: z.array(messageViewSchema),
  turns: z.array(turnViewSchema),
  queue: z.array(queuedViewSchema),
  prompts: z.array(promptViewSchema),
  returned: z.array(returnedTextSchema),
});

export const roomFrameSchema = z.discriminatedUnion("room", [
  z.strictObject({ room: z.literal("list"), feature: z.string(), chats: z.array(chatRowSchema) }),
  roomSnapshotSchema.extend({ room: z.literal("snapshot") }),
  messageViewSchema.extend({ room: z.literal("message") }),
  z.strictObject({
    room: z.literal("message_state"),
    ...chat,
    id: z.string(),
    state: messageStateSchema,
  }),
  z.strictObject({ room: z.literal("accepted"), ...chat, client_id: z.string(), id: z.string() }),
  z.strictObject({
    room: z.literal("not_sent"),
    ...chat,
    client_id: z.string(),
    reason: z.string(),
  }),
  z.strictObject({ room: z.literal("queue"), ...chat, queue: z.array(queuedViewSchema) }),
  z.strictObject({ room: z.literal("people"), ...chat, people: z.array(personViewSchema) }),
  z.strictObject({
    room: z.literal("typing"),
    ...chat,
    names: z.array(z.string()),
    several: z.boolean(),
  }),
  z.strictObject({ room: z.literal("turn"), ...chat, delta: z.lazy(() => chatDeltaSchema) }),
  promptViewSchema.extend({ room: z.literal("prompt") }),
  z.strictObject({
    room: z.literal("stopped"),
    ...chat,
    by: personViewSchema,
    returned: z.number().int().min(0).max(4294967295),
  }),
  z.strictObject({
    room: z.literal("ended"),
    ...chat,
    by: personViewSchema.nullable(),
    cause: z.string(),
  }),
  z.strictObject({ room: z.literal("returned"), ...chat, texts: z.array(returnedTextSchema) }),
]);

const sessionId = { session_id: z.string() };
export const sessionFrameSchema = z.strictObject({
  frame: z.literal("session"),
  ...sessionId,
  delta: z.lazy(() => chatDeltaSchema),
});
export const sessionSnapshotFrameSchema = z.strictObject({
  frame: z.literal("session_snapshot"),
  ...sessionId,
  snapshot: z.lazy(() => chatSnapshotSchema),
});

const roomTag = { frame: z.literal("room") };
const [firstRoomFrame, ...otherRoomFrames] = roomFrameSchema.options;
const roomFrames = [
  firstRoomFrame.extend(roomTag),
  ...otherRoomFrames.map((room) => room.extend(roomTag)),
] as const;
export const hostedChatFrameSchema = z.discriminatedUnion("frame", [
  z.discriminatedUnion("room", roomFrames),
  sessionFrameSchema,
  sessionSnapshotFrameSchema,
]);

const chatWire = { type: z.literal("chat") };
export const hostedChatMessageSchema = z.union([
  ...roomFrames.map((room) => room.extend(chatWire)),
  sessionFrameSchema.extend(chatWire),
  sessionSnapshotFrameSchema.extend(chatWire),
]);

// These commands carry no correlation id on the wire.
const noClientId = { client_id: z.never().optional() };
export const roomCommandSchemas = [
  z.strictObject({ command: z.literal("open"), ...noClientId, ...chat }),
  z.strictObject({ command: z.literal("close"), ...noClientId, ...chat }),
  z.strictObject({ command: z.literal("typing"), ...noClientId, ...chat }),
  z.strictObject({ command: z.literal("list"), ...noClientId, feature: z.string() }),
  z.strictObject({ command: z.literal("reclaim"), ...noClientId, ...chat, message: z.string() }),
  z.strictObject({
    command: z.literal("post"),
    chat: z.string().nullish(),
    feature: z.string(),
    plan: z.string().nullish(),
    offer: z.string().nullish(),
    client_id: z.string(),
    text: z.string(),
    attachments: z.array(z.lazy(() => anyAttachmentInputSchema)),
    threads: z
      .array(z.strictObject({ attachment: z.number().int().min(0), thread: z.string() }))
      .optional(),
    mentions: z.array(z.string()).optional(),
    /** The page being read, offered to Claude; the room delivers it once per session. */
    viewed: z.lazy(() => attachmentInputSchema).optional(),
  }),
] as const;

export const roomCommandSchema = z.discriminatedUnion("command", roomCommandSchemas);
export type RoomCommand = z.infer<typeof roomCommandSchema>;

export type ChatRow = z.infer<typeof chatRowSchema>;
export type LastMessage = z.infer<typeof lastMessageSchema>;
export type RoomState = z.infer<typeof roomStateSchema>;
export type MessageView = z.infer<typeof messageViewSchema>;
export type MessageState = z.infer<typeof messageStateSchema>;
export type TurnView = z.infer<typeof turnViewSchema>;
export type QueuedView = z.infer<typeof queuedViewSchema>;
export type PromptView = z.infer<typeof promptViewSchema>;
export type ReturnedText = z.infer<typeof returnedTextSchema>;
export type RoomSnapshot = z.infer<typeof roomSnapshotSchema>;
export type RoomFrame = z.infer<typeof roomFrameSchema>;
