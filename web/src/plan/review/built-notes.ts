import { atom, type Atom, type PrimitiveAtom } from "jotai";
import { useAtomValue, useSetAtom } from "jotai/react";
import { unwrap } from "jotai/utils";

import type { ApiResult } from "@/plan/api/client";
import { connectionEpochAtom } from "@/plan/state/atoms";

import { getBuilt, type BuiltResponse } from "./api";
import { hashesAtom } from "./live";

export type BuiltNote = BuiltResponse["notes"][number];
type BuiltLoad = ApiResult<BuiltResponse>;
/** An answer and the `retry` count it was asked under. */
type Loaded = { attempt: number; result: BuiltLoad };
type Entry = { attempt: PrimitiveAtom<number>; loaded: Atom<Loaded | null> };

/** A plan that built from a product section, and the last commit before it did (null when none). */
export interface Build {
  slug: string;
  built: string;
  commit: string | null;
}

/**
 * What a section's notes depend on: the section's own text and the commits (its change date), and
 * the plans that implement it and their run reviews (which plan implements it, whether it runs or
 * is done, and when it was built). Which plans those are comes from the server's own reading of
 * the plan documents, so the client cannot name them without the answer itself: every document's
 * hash counts. A string, so a hashes answer that says what the last one did asks for nothing.
 */
const hashesVersion = atom((get) => JSON.stringify(get(hashesAtom)));

// Never pruned: one small entry per section path visited in this tab; revisit if entries grow larger.
const entries = new Map<string, Entry>();

/** A page that is no product section: nothing is asked and nothing ever answers. */
const NO_SECTION: Entry = { attempt: atom(0), loaded: atom<Loaded | null>(null) };

/**
 * The one request of a section's build notes, whoever reads them: the heading's status notes and
 * its See what changed share it. Asked again when any document's hash or the head
 * changes (`hashesVersion`), on a reconnect and on `retry`. The last answer
 * stays while the next is on its way (resetting it would flash a placeholder and move the page
 * header under the reader).
 */
function entryOf(section: string | null): Entry {
  if (section === null) return NO_SECTION;
  const held = entries.get(section);
  if (held) return held;
  const attempt = atom(0);
  const fetched = atom((get) => {
    get(connectionEpochAtom);
    get(hashesVersion);
    const asked = get(attempt);
    return getBuilt(section).then((result): Loaded => ({ attempt: asked, result }));
  });
  const entry = { attempt, loaded: unwrap(fetched, (previous) => previous ?? null) };
  entries.set(section, entry);
  return entry;
}

/**
 * The build notes of one product section (`/api/built`), null until the first answer; `retry` asks
 * again from scratch. A null `section` (a page that is not one) asks nothing and stays null.
 */
export function useBuiltNotes(section: string | null): {
  load: BuiltLoad | null;
  retry: () => void;
} {
  const { attempt, loaded } = entryOf(section);
  const asked = useAtomValue(attempt);
  const answer = useAtomValue(loaded);
  const bump = useSetAtom(attempt);
  return {
    load: answer?.attempt === asked ? answer.result : null,
    retry: () => bump((count) => count + 1),
  };
}

/** The plans a section changed after, in the order the server names them. */
export function useBuilds(section: string): Build[] {
  const { load } = useBuiltNotes(section);
  if (!load?.ok) return [];
  return load.value.notes.flatMap((note) =>
    note.kind === "changed_after"
      ? [{ slug: note.slug, built: note.built, commit: note.base_commit }]
      : [],
  );
}
