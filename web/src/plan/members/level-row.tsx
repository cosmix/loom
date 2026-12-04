import { ChevronDownIcon } from "lucide-react";
import { DropdownMenu } from "radix-ui";
import { useState } from "react";

import type { z } from "@/api/zod";
import { Button } from "@/components/ui/button";
import type { levelsViewSchema, PersonView } from "@/plan/api/schema";
import { Untrusted, visibleControls } from "@/plan/chat/visible-controls";
import { initials } from "@/plan/header/presence";
import { ActionError } from "@/plan/ui/action-error";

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

type LevelMenuProps = {
  choices: readonly RequestedLevel[];
  person: PersonView;
  save: SaveLevel;
};

function LevelMenu({ choices, person, save }: LevelMenuProps) {
  const [open, setOpen] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const name = person.email ? `${person.display_name} (${person.email})` : person.display_name;

  async function changeLevel(level: RequestedLevel) {
    if (saving) return;
    setOpen(false);
    setSaving(true);
    setError(null);
    setError(await save(person.id, level));
    setSaving(false);
  }

  return (
    <>
      {choices.length > 0 && (
        <DropdownMenu.Root open={open} onOpenChange={(next) => setOpen(next && !saving)}>
          <DropdownMenu.Trigger asChild>
            <Button
              type="button"
              variant="ghost"
              data-look="quiet"
              className="plan-button roles-row__menu"
              aria-label={`Change level for ${visibleControls(name)}`}
              aria-disabled={saving}
            >
              {saving ? "Saving…" : "Change level"}
              <ChevronDownIcon aria-hidden="true" />
            </Button>
          </DropdownMenu.Trigger>
          <DropdownMenu.Portal>
            <DropdownMenu.Content className="roles-menu" data-loom-plan align="end" sideOffset={4}>
              {choices.map((level) => (
                <DropdownMenu.Item key={level} onSelect={() => void changeLevel(level)}>
                  {LEVEL_LABEL[level]}
                </DropdownMenu.Item>
              ))}
            </DropdownMenu.Content>
          </DropdownMenu.Portal>
        </DropdownMenu.Root>
      )}
      {error && <ActionError message={error} />}
    </>
  );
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
      <LevelMenu person={person} choices={levelChoices(entry, own, mayManage)} save={save} />
    </li>
  );
}
