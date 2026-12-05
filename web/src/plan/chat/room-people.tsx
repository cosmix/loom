import type { PersonView } from "@/plan/api/schema-person";
import { PresenceAvatar } from "@/plan/live/presence-bar";
import { visibleControls } from "./visible-controls";

export function RoomAvatar({ person, feature }: { person: PersonView; feature: string }) {
  const name = visibleControls(person.display_name);
  return (
    <span title={name}>
      <PresenceAvatar feature={feature} personId={person.id} name={name} avatar={person.avatar} />
    </span>
  );
}

export function RoomPeople({ people, feature }: { people: PersonView[]; feature: string }) {
  if (!people.length) return null;
  return (
    <span
      className="chat-room-people"
      role="group"
      aria-label={[
        "People in this chat",
        ...people.map((person) => visibleControls(person.display_name)),
      ].join(", ")}
    >
      {people.map((person) => (
        <RoomAvatar key={person.id} person={person} feature={feature} />
      ))}
    </span>
  );
}
