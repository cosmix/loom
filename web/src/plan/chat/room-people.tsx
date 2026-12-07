import type { PersonView } from "@/plan/api/schema-person";
import { personName } from "@/plan/live/person-place";
import { PresenceAvatar } from "@/plan/live/presence-bar";
import { visibleControls } from "./visible-controls";

/**
 * A ringed avatar draws its ring outside its box below 28px (live/person-avatar.tsx), so a smaller
 * one hangs 4px out of its column and is cut by anything that clips there. From 28px the ring is
 * inside the box. The sheets size the transcript's gutter from it (room-head.css, `--chat-avatar`).
 */
const AVATAR_SIZE = 28;

export function RoomAvatar({
  person,
  feature,
  size = AVATAR_SIZE,
}: {
  person: PersonView;
  feature: string;
  size?: number;
}) {
  const name = visibleControls(personName(person.display_name));
  return (
    <span className="chat-room-avatar" title={name}>
      <PresenceAvatar
        feature={feature}
        personId={person.id}
        name={name}
        avatar={person.avatar}
        size={size}
      />
    </span>
  );
}

/** Claude's mark in Claude's colour, the size of a person's avatar: who a reply is from. */
export function ClaudeAvatar({ feature }: { feature: string }) {
  return (
    <span className="chat-room-avatar" data-claude="">
      <PresenceAvatar
        feature={feature}
        personId=""
        name="Claude"
        avatar={null}
        size={AVATAR_SIZE}
      />
    </span>
  );
}

/** The most avatars a stack shows; past it the last place is a count of the rest. */
const ROW_LIMIT = 4;
const HEAD_LIMIT = 6;

/**
 * The people in a chat, as a stack. `decorative` is for a stack inside a control whose own name
 * already says what it is (a list row): it adds no name of its own. Past its limit a stack ends in
 * a "+N" count, so a crowded chat keeps its line.
 */
export function RoomPeople({
  people,
  feature,
  decorative = false,
}: {
  people: PersonView[];
  feature: string;
  decorative?: boolean;
}) {
  if (!people.length) return null;
  const limit = decorative ? ROW_LIMIT : HEAD_LIMIT;
  const hidden = people.length > limit ? people.length - (limit - 1) : 0;
  const stack = (
    <>
      {people.slice(0, people.length - hidden).map((person) => (
        <RoomAvatar key={person.id} person={person} feature={feature} />
      ))}
      {hidden > 0 && <span className="chat-room-people-more">+{hidden}</span>}
    </>
  );
  if (decorative) {
    return (
      <span className="chat-room-people" aria-hidden="true">
        {stack}
      </span>
    );
  }
  return (
    <span
      className="chat-room-people"
      role="group"
      aria-label={[
        "People in this chat",
        ...people.map((person) => visibleControls(personName(person.display_name))),
      ].join(", ")}
    >
      {stack}
    </span>
  );
}
