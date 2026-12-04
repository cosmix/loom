import { useStore } from "jotai/react";
import { Popover as RadixPopover, Tooltip } from "radix-ui";
import type { ReactElement, ReactNode } from "react";
import { useLocation, useNavigate } from "react-router";

import type { LiveLocation, LivePresenceEntry } from "@/plan/api/schema-live-presence";
import { screenOfPath } from "@/plan/chat/session-home";
import { revealChat } from "@/plan/chat/sheet-state";
import { Untrusted, visibleControls } from "@/plan/chat/visible-controls";
import { sourceHref } from "@/plan/feature/source-href";
import { summaryPathnameOfSource } from "@/plan/feature/spine-model";
import { featureHref } from "@/plan/feature/use-feature";
import { Popover, PopoverContent, PopoverTrigger } from "@/plan/header/popover";
import { ROLE_LABEL } from "@/plan/members/role-row";
import { kickoffHref } from "@/plan/new/kickoff-state";
import { featuresAtom, kickoffAtom, kickoffDraftsAtom } from "@/plan/state/atoms";

import { sendPresence } from "./presence-atoms";

const CLOCK = new Intl.DateTimeFormat(undefined, {
  hour: "2-digit",
  minute: "2-digit",
  hourCycle: "h23",
});

const PAGE_HREFS = new Map([
  ["Product overview", "product"],
  ["Vision", "vision"],
  ["Plans", "metaplan"],
  ["Coverage", "coverage"],
  ["Findings", "findings"],
]);

export function presenceName(entry: LivePresenceEntry): string {
  return entry.claude || entry.person === "" ? "Claude" : entry.name || entry.person;
}

function locationLabel(location: LiveLocation): string {
  switch (location.kind) {
    case "page":
      return location.label;
    case "chat":
      return `Chat: ${location.name}`;
    case "document": {
      const file = location.path.split("/").at(-1) ?? location.path;
      const place = location.summary ? summaryLabel(location.path, file) : file;
      return location.editing ? `${place} (editing)` : place;
    }
  }
}

function summaryLabel(path: string, file: string): string {
  if (/^product\/[^/]+\/index\.md$/.test(path)) return "Vision";
  if (/^plans\/[^/]+\/index\.md$/.test(path)) return "Metaplan";
  return `${file.replace(/\.md$/, "")} summary`;
}

function presenceDetails(entry: LivePresenceEntry): string[] {
  const awaySince =
    entry.away_since_ms === undefined ? NaN : new Date(entry.away_since_ms).getTime();
  const away = Number.isFinite(awaySince) ? `away since ${CLOCK.format(awaySince)}` : "away";
  return [
    ...(entry.role ? [ROLE_LABEL[entry.role]] : []),
    locationLabel(entry.location),
    ...(entry.away ? [away] : []),
  ];
}

export function presenceLabel(entry: LivePresenceEntry): string {
  return [presenceName(entry), ...presenceDetails(entry)].map(visibleControls).join(", ");
}

function Details({ entry }: { entry: LivePresenceEntry }) {
  return (
    <span className="live-presence-details">
      <strong>
        <Untrusted text={presenceName(entry)} />
      </strong>
      {presenceDetails(entry).map((text, index) => (
        <Untrusted key={index} text={text} />
      ))}
    </span>
  );
}

export function PresenceTooltip({
  children,
  content,
}: {
  children: ReactElement;
  content: ReactNode;
}) {
  return (
    <Tooltip.Root>
      <Tooltip.Trigger asChild>{children}</Tooltip.Trigger>
      <Tooltip.Portal>
        <Tooltip.Content
          data-slot="popover-content"
          className="live-presence-tooltip"
          side="bottom"
        >
          {content}
        </Tooltip.Content>
      </Tooltip.Portal>
    </Tooltip.Root>
  );
}

function useGoTo(feature: string, place: LiveLocation): () => void {
  const store = useStore();
  const navigate = useNavigate();
  const { pathname } = useLocation();

  return () => {
    const home = `/f/${encodeURIComponent(feature)}`;
    switch (place.kind) {
      case "page": {
        const page = PAGE_HREFS.get(place.label);
        const href = page ? featureHref(feature, page) : place.label === "Files" ? "/files" : home;
        void navigate(href);
        break;
      }
      case "document": {
        if (place.path.split("/").some((part) => !part || part === "." || part === "..")) break;
        const source = sourceHref(place.path);
        const checklist = store.get(featuresAtom).find((item) => item.feature === feature);
        const summary = place.summary && checklist && summaryPathnameOfSource(checklist, source);
        void navigate(summary || source);
        break;
      }
      case "chat": {
        const kickoff =
          store.get(kickoffAtom)?.session === place.id ||
          store.get(kickoffDraftsAtom).some(({ session }) => session === place.id);
        if (kickoff) {
          void navigate(kickoffHref(place.id));
        } else {
          if (screenOfPath(pathname).feature !== feature) void navigate(home);
          revealChat(store);
        }
        break;
      }
    }
  };
}

export function PresenceCard({
  entry,
  feature,
  own,
  expanded,
  avatar,
}: {
  entry: LivePresenceEntry;
  feature: string;
  own: boolean;
  expanded: boolean;
  avatar: ReactElement;
}) {
  const goTo = useGoTo(feature, entry.location);
  const label = presenceLabel(entry);
  if (own) {
    return expanded ? (
      <span className="live-presence-person">
        {avatar}
        <Details entry={entry} />
      </span>
    ) : (
      <PresenceTooltip content={<Details entry={entry} />}>
        <span className="live-presence-person" role="img" aria-label={label} tabIndex={0}>
          {avatar}
        </span>
      </PresenceTooltip>
    );
  }
  const trigger = (
    <PopoverTrigger asChild>
      <button type="button" className="live-presence-person" aria-label={label}>
        {avatar}
        {expanded && <Details entry={entry} />}
      </button>
    </PopoverTrigger>
  );
  return (
    <Popover>
      {expanded ? (
        trigger
      ) : (
        <PresenceTooltip content={<Details entry={entry} />}>{trigger}</PresenceTooltip>
      )}
      <PresenceActions entry={entry} goTo={goTo} />
    </Popover>
  );
}

function PresenceActions({ entry, goTo }: { entry: LivePresenceEntry; goTo: () => void }) {
  const store = useStore();
  const follow = () =>
    sendPresence(store, {
      type: "live_presence",
      command: "follow",
      target: entry.person,
    });
  return (
    <PopoverContent
      aria-label={`Actions for ${visibleControls(presenceName(entry))}`}
      className="live-presence-popover live-presence-actions"
    >
      <Details entry={entry} />
      <RadixPopover.Close asChild>
        <button type="button" onClick={goTo}>
          Go to
        </button>
      </RadixPopover.Close>
      {entry.person && !entry.claude && (
        <RadixPopover.Close asChild>
          <button type="button" onClick={follow}>
            Follow
          </button>
        </RadixPopover.Close>
      )}
    </PopoverContent>
  );
}
