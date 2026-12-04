import type { z } from "@/api/zod";
import type { rolesViewSchema } from "@/plan/api/schema";
import { ChangeLog } from "@/plan/members/change-menu";

type LogEntry = z.infer<typeof rolesViewSchema>["log"][number];

function describeChange({ actor, subject, subject_kind, subject_person, kind, role }: LogEntry) {
  const target = subject_person?.display_name ?? subject;
  if (subject_kind === "group") {
    if (role === "viewer") {
      return actor
        ? `${actor.display_name} removed the grant for ${target}`
        : `Grant removed for ${target}`;
    }
    return actor ? `${actor.display_name} gave ${target} ${role}` : `${target} was granted ${role}`;
  }
  if (kind === "role_changed" && actor && actor.id === (subject_person?.id ?? subject)) {
    const verb = role === "viewer" ? "lowered" : "changed";
    return `${actor.display_name} ${verb} their role to ${role}`;
  }
  const title = role === "editor" || role === "owner" ? `an ${role}` : `a ${role}`;
  return actor ? `${actor.display_name} made ${target} ${title}` : `${target} became ${title}`;
}

export function RoleLog({ entries }: { entries: readonly LogEntry[] }) {
  return <ChangeLog title="Role changes" entries={entries} describe={describeChange} />;
}
