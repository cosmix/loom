import type { PersonView } from "@/plan/api/schema";

/** One row of the list: Claude (where the field may address it) or a person. */
export type MentionEntry =
  | { kind: "claude" }
  | { kind: "person"; person: PersonView; here: boolean; you: boolean };

export function entryKey(entry: MentionEntry): string {
  return entry.kind === "claude" ? "claude" : `person:${entry.person.id}`;
}

/** The name an inserted mention carries. */
export function entryName(entry: MentionEntry): string {
  return entry.kind === "claude" ? "claude" : entry.person.display_name;
}

const lower = (text: string) => text.toLocaleLowerCase();

/**
 * How well `person` fits what was typed, best first: the name starts with it (0), any word of the
 * name or the email starts with it (1), the name holds it somewhere (2); null when none does.
 */
function matchTier(person: PersonView, typed: string): number | null {
  if (typed === "") return 0;
  const name = lower(person.display_name);
  if (name.startsWith(typed)) return 0;
  const email = lower(person.email ?? "");
  if (name.split(/[\s._-]+/u).some((word) => word.startsWith(typed)) || email.startsWith(typed))
    return 1;
  return name.includes(typed) ? 2 : null;
}

export type EntryContext = {
  prefix: string;
  people: PersonView[];
  /** Whether Claude is offered: only where the field may address it. */
  claude: boolean;
  /** The ids of the people in the planner now. */
  here: ReadonlySet<string>;
  /** The reader's own id: they stay in the list, after everyone else of the same fit. */
  you: string | null;
};

/**
 * The rows for what was typed after the `@`: Claude first when it matches, then people by fit,
 * those here now before those who are not, the reader last of their fit. Case does not matter.
 */
export function mentionEntries({
  prefix,
  people,
  claude,
  here,
  you,
}: EntryContext): MentionEntry[] {
  const typed = lower(prefix.trim());
  const rows = people.flatMap((person) => {
    const tier = matchTier(person, typed);
    if (tier === null) return [];
    const self = person.id === you;
    const present = here.has(person.id);
    return [{ entry: { kind: "person", person, here: present, you: self } as const, tier }];
  });
  rows.sort(
    (a, b) =>
      a.tier - b.tier ||
      Number(a.entry.you) - Number(b.entry.you) ||
      Number(b.entry.here) - Number(a.entry.here),
  );
  const entries: MentionEntry[] = rows.map(({ entry }) => entry);
  return claude && "claude".startsWith(typed) ? [{ kind: "claude" }, ...entries] : entries;
}
