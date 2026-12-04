import type { PersonView } from "@/plan/api/schema";
import { Untrusted } from "@/plan/chat/visible-controls";
import { ChangeMenu } from "@/plan/members/change-menu";
import { PersonAvatar } from "@/plan/members/level-row";
import type { FeatureRole } from "@/plan/members/role-atoms";

export const ROLE_LABEL: Record<FeatureRole, string> = {
  viewer: "Viewer",
  commenter: "Commenter",
  editor: "Editor",
  owner: "Owner",
};

export const PERSON_ROLES = ["commenter", "editor", "owner"] as const;
export const GROUP_ROLES = ["commenter", "editor"] as const;
const ORDER = ["viewer", ...PERSON_ROLES] as const;

export type RoleTarget = { who: string } | { group: string };
export type SaveRole = (target: RoleTarget, role: FeatureRole) => Promise<string | null>;

export type RoleEntry = { role: FeatureRole } & (
  | { person: PersonView }
  | { group: string }
  | { invitee: string }
);

function roleChoices(entry: RoleEntry, own: boolean, mayManage: boolean): readonly FeatureRole[] {
  if (own) return ORDER.slice(0, ORDER.indexOf(entry.role));
  if (!mayManage || ("person" in entry && entry.role === "owner")) return [];
  const allowed = "group" in entry ? (["viewer", ...GROUP_ROLES] as const) : ORDER;
  return allowed.filter((role) => role !== entry.role);
}

export function RoleRow({
  entry,
  here,
  own,
  mayManage,
  save,
}: {
  entry: RoleEntry;
  here: boolean;
  own: boolean;
  mayManage: boolean;
  save: SaveRole;
}) {
  const person = "person" in entry ? entry.person : null;
  const name =
    "group" in entry ? entry.group : "invitee" in entry ? entry.invitee : entry.person.display_name;
  const email = person?.email;
  const choices = roleChoices(entry, own, mayManage);
  const target = "group" in entry ? { group: entry.group } : { who: person?.id ?? name };

  return (
    <li className="roles-row">
      {person && <PersonAvatar key={person.avatar} person={person} />}
      <div className="roles-row__identity">
        <div className="roles-row__name">
          <Untrusted text={name} />
          {here && (
            <span className="roles-here" aria-label="Here now">
              Here now
            </span>
          )}
        </div>
        {email && (
          <div className="roles-note">
            <Untrusted text={email} />
          </div>
        )}
        {"invitee" in entry && <div className="roles-note">Not signed in yet</div>}
      </div>
      <span className="roles-row__role">{ROLE_LABEL[entry.role]}</span>
      <ChangeMenu
        label="Change role"
        choices={choices}
        name={email ? `${name} (${email})` : name}
        labels={ROLE_LABEL}
        save={(role) => save(target, role)}
      />
    </li>
  );
}
