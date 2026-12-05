import { z } from "@/api/zod";
import { personViewSchema } from "./schema-person";

export const roleSchema = z.enum(["viewer", "commenter", "editor", "owner"]);
export const levelSchema = z.enum(["owner", "superowner"]);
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
