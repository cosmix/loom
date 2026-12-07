import { useAtomValue } from "jotai/react";
import { Eye } from "lucide-react";
import { Tooltip } from "radix-ui";

import type { LivePresenceEntry } from "@/plan/api/schema-live-presence";
import { Untrusted, visibleControls } from "@/plan/chat/visible-controls";
import { Popover, PopoverContent, PopoverTrigger } from "@/plan/header/popover";
import { useMediaQuery } from "@/lib/use-media-query";
import { serverInfoAtom, youAtom } from "@/plan/state/atoms";

import { FollowController } from "./follow";
import { PersonTag, PresenceAvatar } from "./person-avatar";
import { placeOf, presenceLabel, presenceName } from "./person-place";
import { followersAtom, presenceByFeatureAtom } from "./presence-atoms";
import {
  PresenceCard,
  PersonSummary,
  PersonTooltip,
  PlaceLine,
  useChecklist,
} from "./presence-card";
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

type PeopleProps = {
  feature: string;
  entries: readonly LivePresenceEntry[];
  ownId: string | undefined;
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

/** The avatars in the header: each opens its person's card; your own shows who you are here. */
function PeopleStack({ feature, entries, ownId }: PeopleProps) {
  const checklist = useChecklist(feature);
  return (
    <ul role="list" aria-label="People here" className="people-stack">
      {entries.map((entry) => {
        const label = presenceLabel(entry, checklist);
        const avatar = <StackAvatar feature={feature} entry={entry} size={32} />;
        return (
          <li key={entry.person} className="people-stack-item">
            {entry.person === ownId ? (
              <PersonTooltip content={<PersonSummary feature={feature} entry={entry} />}>
                <span className="people-stack-person" role="img" aria-label={label} tabIndex={0}>
                  {avatar}
                </span>
              </PersonTooltip>
            ) : (
              <PresenceCard
                feature={feature}
                entry={entry}
                label={label}
                className="people-stack-person"
              >
                {avatar}
              </PresenceCard>
            )}
          </li>
        );
      })}
    </ul>
  );
}

/** One row of the full list: avatar, name and place; a row for someone else opens their card. */
function RosterRow({
  feature,
  entry,
  own,
  label,
}: {
  feature: string;
  entry: LivePresenceEntry;
  own: boolean;
  label: string;
}) {
  const place = placeOf(entry.location, useChecklist(feature));
  const name = own ? (
    <>
      <Untrusted text={presenceName(entry)} /> (you)
    </>
  ) : (
    presenceName(entry)
  );
  const tag = (
    <PersonTag
      size="row"
      avatar={<StackAvatar feature={feature} entry={entry} size={28} />}
      name={name}
    >
      <PlaceLine place={place} />
    </PersonTag>
  );
  if (own) return <span className="people-roster-row">{tag}</span>;
  return (
    <PresenceCard
      feature={feature}
      entry={entry}
      label={label}
      className="people-roster-row"
      summary={false}
    >
      {tag}
    </PresenceCard>
  );
}

function PeopleRoster({ feature, entries, ownId, hidden }: PeopleProps & { hidden: number }) {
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
        <p className="people-roster-head">{entries.length} people here</p>
        <ul role="list" aria-label="Everyone here" className="people-roster-list">
          {entries.map((entry) => {
            const label = presenceLabel(entry, checklist);
            return (
              // Your own row has no trigger to carry the label, so the row keeps it.
              <li key={entry.person} aria-label={entry.person === ownId ? label : undefined}>
                <RosterRow
                  feature={feature}
                  entry={entry}
                  own={entry.person === ownId}
                  label={label}
                />
              </li>
            );
          })}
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

export function PresenceBar({
  feature,
  placement = "cluster",
}: {
  feature: string | null;
  placement?: Placement;
}) {
  usePresenceSender(feature);
  const info = useAtomValue(serverInfoAtom);
  const you = useAtomValue(youAtom)?.person ?? info?.you.person;
  const byFeature = useAtomValue(presenceByFeatureAtom);
  const limit = useStackLimit(placement);
  if (!info?.hosted) return null;

  const entries = (feature === null ? undefined : byFeature.get(feature)) ?? [];
  const own = entries.find((entry) => entry.person === you?.id);
  const ordered = own ? [own, ...entries.filter((entry) => entry !== own)] : entries;
  const shown = ordered.length > limit ? ordered.slice(0, limit - 1) : ordered;

  return (
    <Tooltip.Provider delayDuration={300}>
      <FollowController feature={feature} ownId={you?.id} />
      {feature !== null && ordered.length > 0 && (
        <div className="people-bar" data-placement={placement}>
          <PeopleStack feature={feature} ownId={you?.id} entries={shown} />
          {shown.length < ordered.length && (
            <PeopleRoster
              feature={feature}
              ownId={you?.id}
              entries={ordered}
              hidden={ordered.length - shown.length}
            />
          )}
          <Followers />
        </div>
      )}
    </Tooltip.Provider>
  );
}
