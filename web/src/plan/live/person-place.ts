import type { ChecklistView } from "@/plan/api/schema";
import type { LiveLocation, LivePresenceEntry } from "@/plan/api/schema-live-presence";
import { visibleControls } from "@/plan/chat/visible-controls";
import { docRel } from "@/plan/files/address";
import { ROLE_LABEL } from "@/plan/members/role-row";

const CLOCK = new Intl.DateTimeFormat(undefined, {
  hour: "2-digit",
  minute: "2-digit",
  hourCycle: "h23",
});

/** Where a person is: what they are doing there, and the title of the place. */
export type Place = { kind: LiveLocation["kind"]; doing: string; title: string };

/**
 * The label of a person the server has no name for: an open planner's visitor before they pick a
 * nickname. A person id is never shown: on an open planner it is a long hash nobody can read.
 */
export const UNNAMED = "Unnamed";

/** A person's display name, or {@link UNNAMED} when it is blank. */
export function personName(name: string): string {
  return !name || name.trim() === "" ? UNNAMED : name;
}

export function presenceName(entry: LivePresenceEntry): string {
  return entry.claude || entry.person === "" ? "Claude" : personName(entry.name);
}

/**
 * A feature document's title as the planner names it elsewhere: a product section by its number
 * and name, a plan by its title, the two overviews by their page names. Anything else (a brief, a
 * file outside the checklist) keeps its file name.
 */
function documentTitle(path: string, checklist: ChecklistView | undefined): string {
  const file = path.split("/").at(-1) ?? path;
  if (/^product\/[^/]+\/index\.md$/.test(path)) return "Vision";
  if (/^plans\/[^/]+\/index\.md$/.test(path)) return "Metaplan";
  const section = /^product\/[^/]+\/section_([^/]+)\.md$/.exec(path)?.[1];
  const named = section && checklist?.sections.find(({ number }) => number === section);
  if (named) return `Section ${named.number}: ${named.name}`;
  const plan = checklist?.plan_rows.find((row) => docRel(row.path) === path);
  return plan?.title || file;
}

export function placeOf(location: LiveLocation, checklist: ChecklistView | undefined): Place {
  switch (location.kind) {
    case "page":
      return { kind: "page", doing: "On", title: location.label };
    case "chat":
      return { kind: "chat", doing: "In the chat", title: location.name };
    case "document":
      return {
        kind: "document",
        doing: location.editing ? "Editing" : "Reading",
        title: documentTitle(location.path, checklist),
      };
  }
}

/** The place as one phrase for a label: the title, a chat named as one, an edit marked. */
function placePhrase(location: LiveLocation, place: Place): string {
  if (location.kind === "chat") return `Chat: ${place.title}`;
  if (location.kind === "document" && location.editing) return `${place.title} (editing)`;
  return place.title;
}

export function awayPhrase(entry: LivePresenceEntry): string | null {
  if (!entry.away) return null;
  const since = entry.away_since_ms === undefined ? NaN : new Date(entry.away_since_ms).getTime();
  return Number.isFinite(since) ? `away since ${CLOCK.format(since)}` : "away";
}

export function roleWord(entry: LivePresenceEntry): string | null {
  return entry.role && !entry.claude ? ROLE_LABEL[entry.role] : null;
}

/**
 * What a person's avatar announces: name, role, where they are and whether they are away, in that
 * order. Joining and leaving are not announced; the list is read when the reader asks.
 */
export function presenceLabel(entry: LivePresenceEntry, checklist: ChecklistView | undefined) {
  const parts = [
    presenceName(entry),
    roleWord(entry),
    placePhrase(entry.location, placeOf(entry.location, checklist)),
    awayPhrase(entry),
  ];
  return parts
    .filter((part) => part !== null)
    .map(visibleControls)
    .join(", ");
}
