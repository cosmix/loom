import type { z } from "@/api/zod";
import type { rolesViewSchema } from "@/plan/api/schema";
import { Untrusted } from "@/plan/chat/visible-controls";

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
  if (entries.length === 0) return null;
  const newestFirst = [...entries].sort(
    (left, right) => Date.parse(right.at) - Date.parse(left.at),
  );
  return (
    <section className="roles-log">
      <h3>Role changes</h3>
      <ol>
        {newestFirst.map((entry, index) => (
          <li key={index}>
            <Untrusted text={describeChange(entry)} />
            <time className="roles-note" dateTime={entry.at}>
              {new Date(entry.at).toLocaleString([], { dateStyle: "medium", timeStyle: "short" })}
            </time>
          </li>
        ))}
      </ol>
    </section>
  );
}
