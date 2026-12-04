import { useState } from "react";

import type { z } from "@/api/zod";
import type { levelsViewSchema, PersonView } from "@/plan/api/schema";
import { Untrusted } from "@/plan/chat/visible-controls";
import { initials } from "@/plan/header/presence";
import { ChangeMenu } from "@/plan/members/change-menu";

export type LevelEntry = z.infer<typeof levelsViewSchema>["people"][number];
export type RequestedLevel = NonNullable<LevelEntry["level"]> | "none";
export type SaveLevel = (person: string, level: RequestedLevel) => Promise<string | null>;

const LEVEL_LABEL: Record<RequestedLevel, string> = {
  superowner: "Superowner",
  owner: "Owner",
  none: "None",
};

const STEP_DOWN = ["owner", "none"] as const;
const ALL_LEVELS = ["superowner", ...STEP_DOWN] as const;

export function PersonAvatar({ person }: { person: PersonView }) {
  const [failed, setFailed] = useState(false);
  return (
    <span className="plan-avatar plan-avatar-more shrink-0" aria-hidden="true">
      {person.avatar && !failed ? (
        <img
          src={person.avatar}
          alt=""
          referrerPolicy="no-referrer"
          className="size-full rounded-full object-cover"
          onError={() => setFailed(true)}
        />
      ) : (
        initials(person.display_name)
      )}
    </span>
  );
}

function levelChoices(
  entry: LevelEntry,
  own: boolean,
  mayManage: boolean,
): readonly RequestedLevel[] {
  if (!mayManage || entry.configured) return [];
  if (entry.level === "superowner") return own ? STEP_DOWN : [];
  return ALL_LEVELS;
}

export function LevelRow({
  entry,
  own,
  mayManage,
  save,
}: {
  entry: LevelEntry;
  own: boolean;
  mayManage: boolean;
  save: SaveLevel;
}) {
  const { person, level, configured } = entry;
  const name = person.email ? `${person.display_name} (${person.email})` : person.display_name;
  return (
    <li className="roles-row">
      <PersonAvatar key={person.avatar} person={person} />
      <div className="roles-row__identity">
        <div className="roles-row__name">
          <Untrusted text={person.display_name} />
        </div>
        {person.email && (
          <div className="roles-note">
            <Untrusted text={person.email} />
          </div>
        )}
        {configured && <div className="roles-note">Set by your operator</div>}
      </div>
      <span className="roles-row__role">{level && LEVEL_LABEL[level]}</span>
      <ChangeMenu
        label="Change level"
        name={name}
        choices={levelChoices(entry, own, mayManage)}
        labels={LEVEL_LABEL}
        save={(choice) => save(person.id, choice)}
      />
    </li>
  );
}
