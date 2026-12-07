import { useAtomValue } from "jotai/react";
import { Eye } from "lucide-react";
import { Tooltip } from "radix-ui";
import { createPortal } from "react-dom";

import type { LivePresenceEntry } from "@/plan/api/schema-live-presence";
import { Untrusted, visibleControls } from "@/plan/chat/visible-controls";
import { Popover, PopoverContent, PopoverTrigger } from "@/plan/header/popover";
import { useMediaQuery } from "@/lib/use-media-query";
import { serverInfoAtom, youAtom } from "@/plan/state/atoms";

import { FollowOverlay, useFollowController } from "./follow";
import { PersonTag, PresenceAvatar } from "./person-avatar";
import { placeOf, presenceLabel, presenceName } from "./person-place";
import { followersAtom, presenceByFeatureAtom } from "./presence-atoms";
import { PresenceCard, PersonTooltip, PlaceLine, useChecklist } from "./presence-card";
import { usePresenceSender } from "./presence-sender";

export { PresenceAvatar } from "./person-avatar";

/**
 * Where the bar sits: in the app bar's cluster, which it shares with a dozen controls, or on the
 * narrow header's own row. Past this many avatars the stack ends in "+N", which opens everyone.
 */
type Placement = "cluster" | "row";
const WIDE_CLUSTER = "(min-width: 1440px)";

function useStackLimit(placement: Placement): number {
  const wide = useMediaQuery(WIDE_CLUSTER);
  if (placement === "row") return 8;
  return wide ? 5 : 3;
}

/** Everyone here but you: your own avatar is the account menu in the header (`PersonMenu`). */
type PeopleProps = {
  feature: string;
  entries: readonly LivePresenceEntry[];
};

function StackAvatar({
  feature,
  entry,
  size,
}: {
  feature: string;
  entry: LivePresenceEntry;
  size: number;
}) {
  return (
    <PresenceAvatar
      feature={feature}
      personId={entry.claude ? "" : entry.person}
      name={presenceName(entry)}
      avatar={entry.avatar}
      size={size}
      away={entry.away}
    />
  );
}

/** The avatars in the header: each opens its person's card. */
function PeopleStack({ feature, entries }: PeopleProps) {
  const checklist = useChecklist(feature);
  return (
    <ul role="list" aria-label="People here" className="people-stack">
      {entries.map((entry) => (
        <li key={entry.person} className="people-stack-item">
          <PresenceCard
            feature={feature}
            entry={entry}
            label={presenceLabel(entry, checklist)}
            className="people-stack-person"
          >
            <StackAvatar feature={feature} entry={entry} size={32} />
          </PresenceCard>
        </li>
      ))}
    </ul>
  );
}

/** One row of the full list: avatar, name and place; a row opens the person's card. */
function RosterRow({
  feature,
  entry,
  label,
}: {
  feature: string;
  entry: LivePresenceEntry;
  label: string;
}) {
  const place = placeOf(entry.location, useChecklist(feature));
  return (
    <PresenceCard
      feature={feature}
      entry={entry}
      label={label}
      className="people-roster-row"
      summary={false}
    >
      <PersonTag
        size="row"
        avatar={<StackAvatar feature={feature} entry={entry} size={28} />}
        name={presenceName(entry)}
      >
        <PlaceLine place={place} />
      </PersonTag>
    </PresenceCard>
  );
}

function PeopleRoster({ feature, entries, hidden }: PeopleProps & { hidden: number }) {
  const checklist = useChecklist(feature);
  return (
    <Popover>
      <PopoverTrigger asChild>
        <button
          type="button"
          className="people-more"
          aria-label={`+${hidden} more people, show full list`}
        >
          +{hidden}
        </button>
      </PopoverTrigger>
      <PopoverContent aria-label="All people here" className="people-roster" align="end">
        <p className="people-roster-head">{entries.length} others here</p>
        <ul role="list" aria-label="Everyone here" className="people-roster-list">
          {entries.map((entry) => (
            <li key={entry.person}>
              <RosterRow feature={feature} entry={entry} label={presenceLabel(entry, checklist)} />
            </li>
          ))}
        </ul>
      </PopoverContent>
    </Popover>
  );
}

/**
 * "2 following": how many people follow you here. The names are in the text for assistive
 * technology and in a tooltip on hover and focus; the count takes focus only so that the tooltip
 * reaches a keyboard (it has no role: there is nothing to operate).
 */
function Followers() {
  const { count, names } = useAtomValue(followersAtom);
  if (!count) return null;
  const listed = names.map(visibleControls).join(", ");
  return (
    <PersonTooltip content={<Untrusted text={names.join(", ")} />}>
      <span className="people-followers" tabIndex={0}>
        <Eye aria-hidden="true" />
        {count} following
        {listed !== "" && <span className="sr-only">: {listed}</span>}
      </span>
    </PersonTooltip>
  );
}

/**
 * The tab's presence in `feature`, with the bar and follow banner that show it. The presence and
 * the follow last as long as this mount, so a host whose layout moves the bar passes the element
 * to draw it in as `container` (null while there is none) and keeps this mount where it is.
 */
export function PresenceBar({
  feature,
  placement = "cluster",
  container,
}: {
  feature: string | null;
  placement?: Placement;
  container?: Element | null;
}) {
  usePresenceSender(feature);
  const follow = useFollowController(feature);
  const info = useAtomValue(serverInfoAtom);
  const you = useAtomValue(youAtom)?.person ?? info?.you.person;
  const byFeature = useAtomValue(presenceByFeatureAtom);
  const limit = useStackLimit(placement);
  if (!info?.hosted || container === null) return null;

  const entries = (feature === null ? undefined : byFeature.get(feature)) ?? [];
  const ordered = entries.filter((entry) => entry.person !== you?.id);
  const shown = ordered.length > limit ? ordered.slice(0, limit - 1) : ordered;

  const bar = (
    <Tooltip.Provider delayDuration={300}>
      <FollowOverlay shown={follow} />
      {feature !== null && ordered.length > 0 && (
        <div className="people-bar" data-placement={placement}>
          <PeopleStack feature={feature} entries={shown} />
          {shown.length < ordered.length && (
            <PeopleRoster
              feature={feature}
              entries={ordered}
              hidden={ordered.length - shown.length}
            />
          )}
          <Followers />
        </div>
      )}
    </Tooltip.Provider>
  );
  return container === undefined ? bar : createPortal(bar, container);
}
