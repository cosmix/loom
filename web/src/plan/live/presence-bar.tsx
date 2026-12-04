import { useAtom, useAtomValue } from "jotai/react";
import { MousePointer2 } from "lucide-react";
import { Tooltip } from "radix-ui";
import type { CSSProperties } from "react";

import type { LivePresenceEntry } from "@/plan/api/schema-live-presence";
import { Untrusted, visibleControls } from "@/plan/chat/visible-controls";
import { Popover, PopoverContent, PopoverTrigger } from "@/plan/header/popover";
import { PersonAvatar } from "@/plan/members/level-row";
import { serverInfoAtom, youAtom } from "@/plan/state/atoms";

import { FollowController } from "./follow";
import {
  followersAtom,
  personColour,
  presenceByFeatureAtom,
  shareMyPointerAtom,
  showOthersPointersAtom,
} from "./presence-atoms";
import { PresenceCard, PresenceTooltip, presenceLabel, presenceName } from "./presence-card";
import { usePresenceSender } from "./presence-sender";

import "./presence.css";

const MAX_VISIBLE = 8;

function ClaudeMark() {
  // Claude's mark from Simple Icons (https://simpleicons.org/?q=claude).
  return (
    <svg className="live-presence-claude" viewBox="0 0 24 24" fill="currentColor">
      <path d="m4.714 15.956 4.718-2.648.079-.23-.08-.128h-.23l-.79-.048-2.695-.073-2.337-.097-2.265-.122-.57-.121-.535-.704.055-.353.48-.321.685.06 1.518.104 2.277.157 1.651.098 2.447.255h.389l.054-.158-.133-.097-.103-.098-2.356-1.596-2.55-1.688-1.336-.972-.722-.491L2 6.223l-.158-1.008.656-.722.88.06.224.061.893.686 1.906 1.476 2.49 1.833.364.304.146-.104.018-.072-.164-.274-1.354-2.446-1.445-2.49-.644-1.032-.17-.619a3 3 0 0 1-.103-.729L6.287.133 6.7 0l.995.134.42.364.619 1.415L9.735 4.14l1.555 3.03.455.898.243.832.09.255h.159V9.01l.127-1.706.237-2.095.23-2.695.08-.76.376-.91.747-.492.583.28.48.685-.067.444-.286 1.851-.558 2.903-.365 1.942h.213l.243-.242.983-1.306 1.652-2.064.728-.82.85-.904.547-.431h1.032l.759 1.129-.34 1.166-1.063 1.347-.88 1.142-1.263 1.7-.79 1.36.074.11.188-.02 2.853-.606 1.542-.28 1.84-.315.832.388.09.395-.327.807-1.967.486-2.307.462-3.436.813-.043.03.049.061 1.548.146.662.036h1.62l3.018.225.79.522.473.638-.08.485-1.213.62-1.64-.389-3.825-.91-1.31-.329h-.183v.11l1.093 1.068 2.003 1.81 2.508 2.33.127.578-.321.455-.34-.049-2.204-1.657-.85-.747-1.925-1.62h-.127v.17l.443.649 2.343 3.521.122 1.08-.17.353-.607.213-.668-.122-1.372-1.924-1.415-2.168-1.141-1.943-.14.08-.674 7.254-.316.37-.728.28-.607-.461-.322-.747.322-1.476.388-1.924.316-1.53.285-1.9.17-.632-.012-.042-.14.018-1.432 1.967-2.18 2.945-1.724 1.845-.413.164-.716-.37.066-.662.401-.589 2.386-3.036 1.439-1.882.929-1.086-.006-.158h-.055L4.138 18.56l-1.13.146-.485-.456.06-.746.231-.243 1.907-1.312Z" />
    </svg>
  );
}

export function PresenceAvatar({
  feature,
  personId,
  name,
  avatar,
  size = 24,
}: {
  feature: string;
  personId: string;
  name: string;
  avatar?: string | null;
  size?: number;
}) {
  const claude = personId === "";
  const style = {
    "--presence-avatar-size": `${size}px`,
    "--presence-avatar-colour": claude ? "var(--live-colour-0)" : personColour(feature, personId),
  } as CSSProperties;
  return (
    <span className="live-presence-avatar" style={style} aria-hidden="true">
      {claude ? (
        <ClaudeMark />
      ) : (
        <PersonAvatar key={avatar} person={{ id: personId, display_name: name, avatar }} />
      )}
    </span>
  );
}

function PointerPreferences() {
  const [showPointers, setShowPointers] = useAtom(showOthersPointersAtom);
  const [sharePointer, setSharePointer] = useAtom(shareMyPointerAtom);
  return (
    <Popover>
      <PopoverTrigger asChild>
        <button type="button" className="live-presence-control" aria-label="Pointer settings">
          <MousePointer2 size={15} aria-hidden="true" />
        </button>
      </PopoverTrigger>
      <PopoverContent aria-label="Pointer settings" className="live-presence-popover">
        <label className="live-presence-preference">
          <input
            type="checkbox"
            checked={showPointers}
            onChange={(e) => setShowPointers(e.target.checked)}
          />
          Show others' pointers
        </label>
        <label className="live-presence-preference">
          <input
            type="checkbox"
            checked={sharePointer}
            onChange={(e) => setSharePointer(e.target.checked)}
          />
          Share my pointer
        </label>
      </PopoverContent>
    </Popover>
  );
}

function Followers() {
  const { count, names } = useAtomValue(followersAtom);
  if (!count) return null;
  const label = [`${count} following`, ...names.map(visibleControls)].join(", ");
  return (
    <PresenceTooltip content={<Untrusted text={names.join(", ")} />}>
      <span className="live-presence-followers" role="group" aria-label={label} tabIndex={0}>
        {count} following
      </span>
    </PresenceTooltip>
  );
}

type PresenceListProps = {
  feature: string;
  entries: readonly LivePresenceEntry[];
  ownId: string | undefined;
};

function PresenceList({
  feature,
  entries,
  ownId,
  expanded = false,
}: PresenceListProps & {
  expanded?: boolean;
}) {
  return (
    <ul
      role="list"
      aria-label="People here"
      className={expanded ? "live-presence-full" : "live-presence-list"}
    >
      {entries.map((entry) => {
        const own = entry.person === ownId;
        return (
          <li key={entry.person} aria-label={presenceLabel(entry)} className="live-presence-entry">
            <PresenceCard
              feature={feature}
              entry={entry}
              own={own}
              expanded={expanded}
              avatar={
                <span className="live-presence-portrait" data-away={entry.away || undefined}>
                  <PresenceAvatar
                    feature={feature}
                    personId={entry.claude ? "" : entry.person}
                    name={presenceName(entry)}
                    avatar={entry.avatar}
                  />
                </span>
              }
            />
            {own && !expanded && <Followers />}
          </li>
        );
      })}
    </ul>
  );
}

function PresenceOverflow(props: PresenceListProps) {
  const remaining = props.entries.length - MAX_VISIBLE;
  return (
    <Popover>
      <PopoverTrigger asChild>
        <button
          type="button"
          className="live-presence-control"
          aria-label={`+${remaining} more people, show full list`}
        >
          +{remaining}
        </button>
      </PopoverTrigger>
      <PopoverContent
        aria-label="All people here"
        className="live-presence-popover live-presence-roster"
      >
        <PresenceList {...props} expanded />
      </PopoverContent>
    </Popover>
  );
}

export function PresenceBar({ feature }: { feature: string | null }) {
  usePresenceSender(feature);
  const info = useAtomValue(serverInfoAtom);
  const you = useAtomValue(youAtom)?.person ?? info?.you.person;
  const byFeature = useAtomValue(presenceByFeatureAtom);
  if (!info?.hosted) return null;

  const entries = (feature === null ? undefined : byFeature.get(feature)) ?? [];
  const own = entries.find((entry) => entry.person === you?.id);
  const ordered = own ? [own, ...entries.filter((entry) => entry !== own)] : entries;

  return (
    <Tooltip.Provider>
      <FollowController feature={feature} ownId={you?.id} />
      {feature !== null && (
        <div className="live-presence-bar">
          {ordered.length > 0 && (
            <PresenceList
              feature={feature}
              ownId={you?.id}
              entries={ordered.slice(0, MAX_VISIBLE)}
            />
          )}
          {ordered.length > MAX_VISIBLE && (
            <PresenceOverflow feature={feature} ownId={you?.id} entries={ordered} />
          )}
          <PointerPreferences />
        </div>
      )}
    </Tooltip.Provider>
  );
}
