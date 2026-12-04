import { z } from "@/api/zod";
import { backgroundMessageSchemas } from "./schema-background";
import { commandsMessageSchemas } from "./schema-session-commands";
import { chatMessageSchema, chatWireCommandSchema } from "./schema-chat";
import { conceptMessageSchemas } from "./schema-concept";
import { filesMessageSchemas, planStateViewSchema } from "./schema-files";
import { kickoffMessageSchemas } from "./schema-kickoff";
import { liveWritingMessageSchema, writingCommandSchema } from "./schema-live-writing";
import { pressureMessageSchemas } from "./schema-pressure";
import { runMessageSchemas } from "./schema-run";
import { reviewWireCommandSchema, reviewWireMessageSchema } from "./schema-review";
import { summaryMessageSchemas } from "./schema-summaries";
import { traceMessageSchemas } from "./schema-trace";

export const PREREQ_KINDS = ["tmux", "claude", "claude_login", "sandbox"] as const;
export const STEP_MARKS = ["done", "gap", "active", "optional"] as const;
export const CURRENT_KINDS = ["step", "ready", "ready_all_done"] as const;
export const OFFER_KINDS = [
  "start_vision",
  "fix_vision_table",
  "write_section",
  "add_section_to_vision",
  "start_metaplan",
  "write_plan",
  "pressure_test",
  "start_run",
  "plan_follow_ups",
  "draft_all_sections",
  "draft_all_plans",
  "move_into_feature",
  "review_feature",
  "address_findings",
] as const;
export const PLAN_MESSAGE_TYPES = [
  "hello",
  "presence",
  "authoring",
  "checklist",
  "server_stopping",
  "signed_out",
  "membership_changed",
  "members_changed",
  "level_changed",
  "refused",
  "tree_changed",
  "doc_changed",
  "validation",
  "concept_changed",
  "summary_panel",
  "summary_question",
  "summary_question_closed",
  "summary_turn_cost",
  "pressure_run",
  "pressure_options_changed",
  "run_state",
  "run_output",
  "run_strip",
  "kickoff",
  "draft_team",
  "kickoff_drafts",
  "trace_changed",
  "settle_commit",
  "background",
  "commands",
  "live",
  "live_writing",
] as const;
export const CLIENT_MESSAGE_TYPES = ["set_name", "reading", "live", "live_writing"] as const;
export const LIVE_EVENTS = ["opened", "edit_refused", "role_changed", "refused", "ack"] as const;
export const LIVE_COMMANDS = ["open", "close"] as const;
export const prereqKindSchema = z.enum(PREREQ_KINDS);
export const markViewSchema = z.enum(STEP_MARKS);
export const offerKindSchema = z.enum(OFFER_KINDS);
export const roleSchema = z.enum(["viewer", "commenter", "editor", "owner"]);
export const levelSchema = z.enum(["owner", "superowner"]);
export const personViewSchema = z.strictObject({
  id: z.string(),
  display_name: z.string(),
  email: z.string().nullish(),
  avatar: z.string().nullish(),
});
export const rolesViewSchema = z.strictObject({
  owners: z.array(z.strictObject({ person: personViewSchema })),
  grants: z.array(z.strictObject({ person: personViewSchema, role: roleSchema })),
  groups: z.array(z.strictObject({ group: z.string(), role: roleSchema })),
  pending: z.array(z.strictObject({ invitee: z.string(), role: roleSchema })),
  log: z.array(
    z.strictObject({
      actor: personViewSchema.nullish(),
      subject_kind: z.enum(["person", "group"]),
      subject: z.string(),
      subject_person: personViewSchema.nullish(),
      kind: z.enum(["granted", "role_changed"]),
      role: roleSchema,
      at: z.string(),
    }),
  ),
  may_manage: z.boolean(),
  groups_known: z.boolean(),
});
export const peopleViewSchema = z.strictObject({ people: z.array(personViewSchema) });
export const levelsViewSchema = z.strictObject({
  people: z.array(
    z.strictObject({
      person: personViewSchema,
      level: levelSchema.nullish(),
      configured: z.boolean(),
    }),
  ),
  log: z.array(
    z.strictObject({
      actor: personViewSchema.nullish(),
      subject_person: personViewSchema.nullish(),
      subject: z.string(),
      level: levelSchema.nullish(),
      at: z.string(),
    }),
  ),
  may_manage: z.boolean(),
});
export const youSchema = z.strictObject({
  public_id: z.string(),
  name: z.string(),
  person: personViewSchema.nullish(),
});
export const hostedViewSchema = z.strictObject({
  open: z.boolean(),
  sign_out_url: z.string().nullish(),
  may_create: z.boolean(),
  needs_nickname: z.boolean(),
  level: levelSchema.nullish(),
  email_identifies: z.boolean(),
});
export const missingPrereqSchema = z.strictObject({
  what: prereqKindSchema,
  message: z.string(),
  fix: z.string(),
});
export const serverInfoSchema = z.strictObject({
  project: z.string(),
  project_key: z.string(),
  port: z.number().int().min(0).max(65535),
  remote: z.boolean(),
  read_only: z.array(missingPrereqSchema),
  stopping: z.boolean(),
  summaries_auto: z.boolean().nullish(),
  hosted: hostedViewSchema.nullish(),
  you: youSchema,
});
export const refusedSchema = z.strictObject({ command: z.string(), reason: z.string() });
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
const u8 = z.number().int().min(0).max(255);
export const stepViewSchema = z.strictObject({
  number: u8,
  name: z.string(),
  mark: markViewSchema,
  count: z.string().nullable(),
  label: z.string(),
});
export const currentViewSchema = z.discriminatedUnion("kind", [
  z.strictObject({ kind: z.literal("step"), number: u8 }),
  z.strictObject({ kind: z.literal("ready") }),
  z.strictObject({ kind: z.literal("ready_all_done") }),
]);
export const offerViewSchema = z.strictObject({
  id: z.string(),
  kind: offerKindSchema,
  label: z.string(),
  blocked_reason: z.string().nullable().optional(),
  target: z.string().nullable(),
  feature: z.string().optional(),
  number: z.number().int().min(0).max(4294967295).optional(),
  slug: z.string().optional(),
  metaplan: z.string().optional(),
});
export const itemViewSchema = z.strictObject({
  step: u8,
  text: z.string(),
  path: z.string().nullable(),
  offer: offerViewSchema.nullable(),
});
const u32 = z.number().int().min(0).max(4294967295);
export const sectionViewSchema = z.strictObject({
  number: z.string(),
  name: z.string(),
  written: z.boolean(),
  open_questions: u32,
});
export const planCountsViewSchema = z.strictObject({
  listed: u32,
  total: u32,
  written: u32,
  running: u32,
  done: u32,
});
export const metaplanRowViewSchema = z.strictObject({ path: z.string(), title: z.string() });
export const planRowViewSchema = z.strictObject({
  slug: z.string(),
  path: z.string(),
  title: z.string(),
  state: z.string(),
  pressure_date: z.string().nullable(),
  listed: z.boolean(),
});
export const candidateViewSchema = z.strictObject({
  id: z.string(),
  kind: z.enum(["finding", "question"]),
  stage: z.string(),
  stage_id: z.string(),
  text: z.string(),
  review: z.string(),
});
export const checklistViewSchema = z.strictObject({
  feature: z.string(),
  pitch: z.string().nullable(),
  has_product: z.boolean(),
  sections: z.array(sectionViewSchema),
  plans: planCountsViewSchema,
  untested: u32,
  metaplans: z.array(metaplanRowViewSchema),
  plan_rows: z.array(planRowViewSchema),
  current: currentViewSchema,
  steps: z.array(stepViewSchema),
  primary: offerViewSchema.nullable(),
  secondary: z.array(offerViewSchema),
  items: z.array(itemViewSchema),
  // The server always sends it; optional so the typed ChecklistView literals that build a
  // checklist by hand stay valid. Readers treat an absent list as empty.
  candidates: z.array(candidateViewSchema).optional(),
});
export const standalonePlanViewSchema = z.strictObject({
  slug: z.string(),
  path: z.string(),
  state: planStateViewSchema,
  title: z.string(),
  last_change: z.string().nullable(),
  pressure_date: z.string().nullable(),
  has_summary: z.boolean(),
});
export const projectChecklistViewSchema = z.strictObject({
  checklists: z.array(checklistViewSchema),
  standalone: z.array(standalonePlanViewSchema),
  moves: z.array(offerViewSchema),
});
export const featuresViewSchema = z.strictObject({
  features: z.array(
    z.strictObject({
      name: z.string(),
      has_vision: z.boolean(),
      has_metaplan: z.boolean(),
      checklist: checklistViewSchema,
      role: roleSchema.nullish(),
    }),
  ),
  standalone: z.array(standalonePlanViewSchema),
  moves: z.array(offerViewSchema),
});
export const helloSchema = z.strictObject({
  you: youSchema,
  server: serverInfoSchema,
  ...projectChecklistViewSchema.shape,
  presence: presenceListSchema,
  authoring: authoringViewSchema,
});
export const membershipChangedSchema = z.strictObject({
  type: z.literal("membership_changed"),
  feature: z.string(),
  role: roleSchema,
});
export const membersChangedSchema = z.strictObject({
  type: z.literal("members_changed"),
  feature: z.string(),
});
export const levelChangedSchema = z.strictObject({
  type: z.literal("level_changed"),
  level: levelSchema.nullish(),
});
const live = { type: z.literal("live") };
const liveChannel = z.number().int().min(0).max(65535);
export const liveMessageSchema = z.discriminatedUnion("event", [
  z.strictObject({
    ...live,
    event: z.literal("opened"),
    path: z.string(),
    channel: liveChannel,
    incarnation: z.string(),
    editable: z.boolean(),
  }),
  z.strictObject({
    ...live,
    event: z.literal("edit_refused"),
    channel: liveChannel,
    reason: z.enum(["role", "locked", "too_large", "invalid"]),
  }),
  z.strictObject({
    ...live,
    event: z.literal("role_changed"),
    feature: z.string(),
    role: roleSchema,
  }),
  z.strictObject({ ...live, event: z.literal("refused"), path: z.string(), reason: z.string() }),
  z.strictObject({
    ...live,
    event: z.literal("ack"),
    channel: liveChannel,
    state_vector: z.base64(),
  }),
]);
export const liveCommandSchema = z.discriminatedUnion("command", [
  z.strictObject({ ...live, command: z.literal("open"), path: z.string() }),
  z.strictObject({ ...live, command: z.literal("close"), channel: liveChannel }),
]);
export type LiveMessage = z.infer<typeof liveMessageSchema>;
export type LiveCommand = z.infer<typeof liveCommandSchema>;
export const planMessageSchema = z.discriminatedUnion("type", [
  z.strictObject({ type: z.literal("hello"), ...helloSchema.shape }),
  z.strictObject({ type: z.literal("presence"), ...presenceListSchema.shape }),
  z.strictObject({ type: z.literal("authoring"), ...authoringViewSchema.shape }),
  z.strictObject({ type: z.literal("checklist"), ...projectChecklistViewSchema.shape }),
  z.strictObject({ type: z.literal("server_stopping") }),
  z.strictObject({ type: z.literal("signed_out") }),
  membershipChangedSchema,
  membersChangedSchema,
  levelChangedSchema,
  z.strictObject({ type: z.literal("refused"), ...refusedSchema.shape }),
  ...filesMessageSchemas,
  ...conceptMessageSchemas,
  ...summaryMessageSchemas,
  ...pressureMessageSchemas,
  ...runMessageSchemas,
  ...kickoffMessageSchemas,
  ...traceMessageSchemas,
  ...backgroundMessageSchemas,
  ...commandsMessageSchemas,
  liveWritingMessageSchema,
  z
    .looseObject(live)
    .refine((frame): frame is LiveMessage => liveMessageSchema.safeParse(frame).success),
]);
export const clientMessageSchema = z.discriminatedUnion("type", [
  z.strictObject({ type: z.literal("set_name"), name: z.string() }),
  z.strictObject({ type: z.literal("reading"), path: z.string().nullable() }),
  writingCommandSchema,
  z
    .looseObject(live)
    .refine((frame): frame is LiveCommand => liveCommandSchema.safeParse(frame).success),
]);
export type PrereqKind = z.infer<typeof prereqKindSchema>;
export type MarkView = z.infer<typeof markViewSchema>;
export type OfferKind = z.infer<typeof offerKindSchema>;
export type PersonView = z.infer<typeof personViewSchema>;
export type You = z.infer<typeof youSchema>;
export type HostedView = z.infer<typeof hostedViewSchema>;
export type MissingPrereq = z.infer<typeof missingPrereqSchema>;
export type ServerInfo = z.infer<typeof serverInfoSchema>;
export type Refused = z.infer<typeof refusedSchema>;
export type PresenceEntry = z.infer<typeof presenceEntrySchema>;
export type PresenceList = z.infer<typeof presenceListSchema>;
export type HolderView = z.infer<typeof holderViewSchema>;
export type AuthoringView = z.infer<typeof authoringViewSchema>;
export type StepView = z.infer<typeof stepViewSchema>;
export type CurrentView = z.infer<typeof currentViewSchema>;
export type OfferView = z.infer<typeof offerViewSchema>;
export type ItemView = z.infer<typeof itemViewSchema>;
export type CandidateView = z.infer<typeof candidateViewSchema>;
export type ChecklistView = z.infer<typeof checklistViewSchema>;
export type StandalonePlanView = z.infer<typeof standalonePlanViewSchema>;
export type ProjectChecklistView = z.infer<typeof projectChecklistViewSchema>;
export type Hello = z.infer<typeof helloSchema>;
// Chat and review frames share a `type` tag across several wire shapes, so they sit beside the
// discriminated unions (which the Rust tag-array tests read) rather than inside them.
export const socketMessageSchema = z.union([
  planMessageSchema,
  chatMessageSchema,
  reviewWireMessageSchema,
]);
export const socketCommandSchema = z.union([
  clientMessageSchema,
  chatWireCommandSchema,
  reviewWireCommandSchema,
]);
export type PlanMessage = z.infer<typeof socketMessageSchema>;
export type ClientMessage = z.infer<typeof socketCommandSchema>;
