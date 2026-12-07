import { useAtomValue } from "jotai/react";
import type { CSSProperties, ReactNode } from "react";

import type { PersonView } from "@/plan/api/schema";
import { Untrusted } from "@/plan/chat/visible-controls";
import { PersonAvatar } from "@/plan/members/level-row";

import { CLAUDE_COLOUR } from "./hue";
import { personColour, presenceByFeatureAtom } from "./presence-atoms";

import "./presence.css";
import "./people.css";

/** Where no colour is known yet (the nickname preview before any feature): the muted ink. */
export const NO_COLOUR = "var(--muted-foreground)";

function ClaudeMark() {
  // Claude's mark from Simple Icons (https://simpleicons.org/?q=claude).
  return (
    <svg className="people-claude" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
      <path d="m4.714 15.956 4.718-2.648.079-.23-.08-.128h-.23l-.79-.048-2.695-.073-2.337-.097-2.265-.122-.57-.121-.535-.704.055-.353.48-.321.685.06 1.518.104 2.277.157 1.651.098 2.447.255h.389l.054-.158-.133-.097-.103-.098-2.356-1.596-2.55-1.688-1.336-.972-.722-.491L2 6.223l-.158-1.008.656-.722.88.06.224.061.893.686 1.906 1.476 2.49 1.833.364.304.146-.104.018-.072-.164-.274-1.354-2.446-1.445-2.49-.644-1.032-.17-.619a3 3 0 0 1-.103-.729L6.287.133 6.7 0l.995.134.42.364.619 1.415L9.735 4.14l1.555 3.03.455.898.243.832.09.255h.159V9.01l.127-1.706.237-2.095.23-2.695.08-.76.376-.91.747-.492.583.28.48.685-.067.444-.286 1.851-.558 2.903-.365 1.942h.213l.243-.242.983-1.306 1.652-2.064.728-.82.85-.904.547-.431h1.032l.759 1.129-.34 1.166-1.063 1.347-.88 1.142-1.263 1.7-.79 1.36.074.11.188-.02 2.853-.606 1.542-.28 1.84-.315.832.388.09.395-.327.807-1.967.486-2.307.462-3.436.813-.043.03.049.061 1.548.146.662.036h1.62l3.018.225.79.522.473.638-.08.485-1.213.62-1.64-.389-3.825-.91-1.31-.329h-.183v.11l1.093 1.068 2.003 1.81 2.508 2.33.127.578-.321.455-.34-.049-2.204-1.657-.85-.747-1.925-1.62h-.127v.17l.443.649 2.343 3.521.122 1.08-.17.353-.607.213-.668-.122-1.372-1.924-1.415-2.168-1.141-1.943-.14.08-.674 7.254-.316.37-.728.28-.607-.461-.322-.747.322-1.476.388-1.924.316-1.53.285-1.9.17-.632-.012-.042-.14.018-1.432 1.967-2.18 2.945-1.724 1.845-.413.164-.716-.37.066-.662.401-.589 2.386-3.036 1.439-1.882.929-1.086-.006-.158h-.055L4.138 18.56l-1.13.146-.485-.456.06-.746.231-.243 1.907-1.312Z" />
    </svg>
  );
}

/** The ring and the gap are 2px each at every size (image avatars included). */
const RING = 2;
/** Below this the face would shrink under 20px, so the ring and gap are drawn outside `size`. */
const RING_INSIDE_FROM = 28;

/**
 * A person's avatar wearing their colour: initials or picture, a gap, then a ring in the colour.
 * From 28px `size` is the whole ring's diameter. Smaller avatars (a comment, a history row, the
 * file tree) keep `size` for the face and draw the ring and gap outside it, with a negative margin
 * so the layout box stays `size`; they need 4px of free space on every side. Given an `ink`, the
 * face is filled solid with `colour` and the initials are drawn in `ink` (the nickname preview);
 * without one the face is the tint every roster avatar wears.
 */
export function RingedAvatar({
  person,
  colour,
  size = 24,
  claude = false,
  away = false,
  ink,
}: {
  person: PersonView;
  colour: string;
  size?: number;
  claude?: boolean;
  away?: boolean;
  ink?: string;
}) {
  const bleed = size < RING_INSIDE_FROM ? 2 * RING : 0;
  const style = {
    "--presence-avatar-size": `${size + 2 * bleed}px`,
    "--presence-avatar-colour": colour,
    "--people-ring": `${RING}px`,
    "--people-bleed": `${-bleed}px`,
    ...(ink && { "--presence-avatar-ink": ink }),
  } as CSSProperties;
  return (
    <span
      className="live-presence-avatar people-avatar"
      style={style}
      data-away={away || undefined}
      data-claude={claude || undefined}
      data-filled={ink ? "" : undefined}
      aria-hidden="true"
    >
      {claude ? <ClaudeMark /> : <PersonAvatar key={person.avatar} person={person} />}
    </span>
  );
}

/** The avatar of someone present in `feature`, in the colour the server gave them there. */
export function PresenceAvatar({
  feature,
  personId,
  name,
  avatar,
  size = 24,
  away = false,
}: {
  feature: string;
  personId: string;
  name: string;
  avatar?: string | null;
  size?: number;
  away?: boolean;
}) {
  const claude = personId === "";
  // personColour reads the store without subscribing; this makes the ring follow a recolour.
  useAtomValue(presenceByFeatureAtom);
  return (
    <RingedAvatar
      person={{ id: personId, display_name: name, avatar }}
      colour={claude ? CLAUDE_COLOUR : personColour(feature, personId, name)}
      size={size}
      claude={claude}
      away={away}
    />
  );
}

/** An avatar beside a name and up to two quiet lines: the head of a card, a menu or a row. */
export function PersonTag({
  avatar,
  name,
  children,
  size = "large",
}: {
  avatar: ReactNode;
  name: ReactNode;
  children?: ReactNode;
  size?: "large" | "row";
}) {
  return (
    <span className="people-tag" data-size={size}>
      {avatar}
      <span className="people-tag-text">
        <span className="people-tag-name">
          {typeof name === "string" ? <Untrusted text={name} /> : name}
        </span>
        {children}
      </span>
    </span>
  );
}
