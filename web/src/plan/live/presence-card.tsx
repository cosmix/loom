import { useAtomValue, useStore } from "jotai/react";
import {
  AtSign,
  Eye,
  EyeOff,
  FileText,
  LayoutGrid,
  MessagesSquare,
  Navigation,
} from "lucide-react";
import { DropdownMenu, Tooltip } from "radix-ui";
import { useRef, useState, type ReactNode, type RefObject } from "react";

import type { LivePresenceEntry } from "@/plan/api/schema-live-presence";
import { roomSnapshotAtom } from "@/plan/chat/room-model";
import { Untrusted, visibleControls } from "@/plan/chat/visible-controls";
import { roleForFeatureAtom } from "@/plan/members/role-atoms";
import { featuresAtom } from "@/plan/state/atoms";

import { mentionInChat, toggleFollow, useGoTo } from "./person-actions";
import { PersonTag, PresenceAvatar } from "./person-avatar";
import { awayPhrase, placeOf, presenceName, roleWord, type Place } from "./person-place";
import { followTargetAtom } from "./presence-atoms";

import "./people-card.css";

// follow.tsx reads the display name from here.
export { presenceName } from "./person-place";

const PLACE_GLYPH = { page: LayoutGrid, document: FileText, chat: MessagesSquare } as const;

export function useChecklist(feature: string) {
  return useAtomValue(featuresAtom).find((item) => item.feature === feature);
}

/** "Reading Section 04: Example": what the person is doing, then the place's title. */
export function PlaceLine({ place }: { place: Place }) {
  const Glyph = PLACE_GLYPH[place.kind];
  return (
    <span className="people-place">
      <Glyph aria-hidden="true" />
      <span>
        {place.doing}{" "}
        <span className="people-place-title">
          <Untrusted text={place.title} />
        </span>
      </span>
    </span>
  );
}

/** The quiet lines under a person's name: role, then away. */
export function PersonFacts({ entry }: { entry: LivePresenceEntry }) {
  const role = roleWord(entry);
  const away = awayPhrase(entry);
  if (!role && !away) return null;
  return (
    <span className="people-facts">
      {role && <span>{role}</span>}
      {away && <span className="people-away">{away[0]!.toUpperCase() + away.slice(1)}</span>}
    </span>
  );
}

/**
 * A sighted reader's hover and focus summary. The child's own label already says all of it, but
 * Radix points the trigger's aria-describedby at a hidden copy of the tooltip (and Slot merges a
 * child's own value in rather than letting it clear that one), so a screen reader would announce
 * each person twice. The trigger is therefore a plain wrapper that takes the description; hover
 * and focus events from the child bubble up to it.
 */
export function PersonTooltip({ children, content }: { children: ReactNode; content: ReactNode }) {
  return (
    <Tooltip.Root>
      <Tooltip.Trigger asChild>
        <span className="people-tip">{children}</span>
      </Tooltip.Trigger>
      <Tooltip.Portal>
        <Tooltip.Content data-slot="popover-content" className="people-tooltip" side="bottom">
          {content}
        </Tooltip.Content>
      </Tooltip.Portal>
    </Tooltip.Root>
  );
}

export function PersonSummary({ feature, entry }: { feature: string; entry: LivePresenceEntry }) {
  const place = placeOf(entry.location, useChecklist(feature));
  return (
    <span className="people-summary">
      <strong>
        <Untrusted text={presenceName(entry)} />
      </strong>
      <PlaceLine place={place} />
      <PersonFacts entry={entry} />
    </span>
  );
}

function useMayMention(feature: string): boolean {
  const role = useAtomValue(roleForFeatureAtom)(feature);
  const open = useAtomValue(roomSnapshotAtom)?.chat.feature === feature;
  // A viewer cannot post, and a commenter only answers in a chat that is already open.
  return role !== "viewer" && (role !== "commenter" || open);
}

type CardProps = { feature: string; entry: LivePresenceEntry };

function CardItems({ feature, entry, handOff }: CardProps & { handOff: () => void }) {
  const store = useStore();
  const goTo = useGoTo(feature, entry.location);
  const following = useAtomValue(followTargetAtom) === entry.person;
  const mayMention = useMayMention(feature);
  const person = entry.person !== "" && !entry.claude;
  return (
    <>
      <DropdownMenu.Item className="people-card-item" onSelect={goTo}>
        <Navigation aria-hidden="true" />
        Go to
      </DropdownMenu.Item>
      {person && (
        <DropdownMenu.Item
          className="people-card-item"
          onSelect={() => toggleFollow(store, entry.person)}
        >
          {following ? <EyeOff aria-hidden="true" /> : <Eye aria-hidden="true" />}
          {following ? "Stop following" : "Follow"}
        </DropdownMenu.Item>
      )}
      {person && mayMention && (
        <DropdownMenu.Item
          className="people-card-item"
          onSelect={() => {
            handOff();
            mentionInChat(store, feature, entry);
          }}
        >
          <AtSign aria-hidden="true" />
          Mention in chat
        </DropdownMenu.Item>
      )}
    </>
  );
}

function CardHead({ feature, entry }: { feature: string; entry: LivePresenceEntry }) {
  const place = placeOf(entry.location, useChecklist(feature));
  const avatar = (
    <PresenceAvatar
      feature={feature}
      personId={entry.claude ? "" : entry.person}
      name={presenceName(entry)}
      avatar={entry.avatar}
      size={44}
      away={entry.away}
    />
  );
  // The avatar's label already said all of this; the menu holds only its actions for a reader.
  return (
    <div className="people-card-head" aria-hidden="true">
      <PersonTag avatar={avatar} name={presenceName(entry)}>
        <PersonFacts entry={entry} />
      </PersonTag>
      <PlaceLine place={place} />
    </div>
  );
}

/** The card itself: the person's name tag and place over the actions. */
function CardMenu({ feature, entry, handedOff }: CardProps & { handedOff: RefObject<boolean> }) {
  const name = visibleControls(presenceName(entry));
  return (
    <DropdownMenu.Portal>
      <DropdownMenu.Content
        data-slot="popover-content"
        data-loom-plan
        className="people-card"
        aria-label={`Actions for ${name}`}
        aria-labelledby={undefined}
        align="start"
        sideOffset={8}
        collisionPadding={16}
        onCloseAutoFocus={(event) => {
          if (handedOff.current) event.preventDefault();
          handedOff.current = false;
        }}
      >
        <CardHead feature={feature} entry={entry} />
        <DropdownMenu.Separator className="people-card-rule" />
        <CardItems
          feature={feature}
          entry={entry}
          handOff={() => {
            handedOff.current = true;
          }}
        />
      </DropdownMenu.Content>
    </DropdownMenu.Portal>
  );
}

/**
 * A person's card: a menu opened from their avatar (by click, Enter, Space or Down), with their
 * name beside their colour, where they are, and what the reader can do about it. Arrow keys move
 * through the actions, Escape closes, and focus returns to the avatar unless an action took the
 * reader somewhere else (the chat composer).
 */
export function PresenceCard({
  feature,
  entry,
  label,
  className,
  summary = true,
  children,
}: {
  feature: string;
  entry: LivePresenceEntry;
  label: string;
  className: string;
  /** A bare avatar shows who it is on hover; a row that already reads so does not. */
  summary?: boolean;
  children: ReactNode;
}) {
  const [open, setOpen] = useState(false);
  const handedOff = useRef(false);
  const trigger = (
    <DropdownMenu.Trigger asChild>
      <button
        type="button"
        className={className}
        aria-label={label}
        // Radix opens a menu on pointer down; the card opens on the click, as a button does.
        onPointerDown={(event) => event.preventDefault()}
        onClick={() => setOpen((value) => !value)}
      >
        {children}
      </button>
    </DropdownMenu.Trigger>
  );
  return (
    <DropdownMenu.Root open={open} onOpenChange={setOpen}>
      {summary ? (
        <PersonTooltip content={<PersonSummary feature={feature} entry={entry} />}>
          {trigger}
        </PersonTooltip>
      ) : (
        trigger
      )}
      <CardMenu feature={feature} entry={entry} handedOff={handedOff} />
    </DropdownMenu.Root>
  );
}
