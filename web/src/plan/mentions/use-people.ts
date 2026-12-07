import { useEffect, useRef, useState } from "react";

import { apiGet } from "@/plan/api/client";
import { peopleViewSchema, type PersonView } from "@/plan/api/schema";

export type PeopleLookup = { people: PersonView[]; status: "loading" | "ready" | "failed" };

/** What `/api/people` answered per `q`, for one opening of the list; null is a failed lookup. */
type Answers = { session: number; byQuery: Record<string, PersonView[] | null> };

const NONE: PeopleLookup = { people: [], status: "loading" };

/**
 * The people an `@` can name while the list is open (`session` is the opening's number, null while
 * closed). The server lists everyone who has opened the planner, ten at a time by name prefix, so
 * the answer for an empty query (the first ten) is merged with the one for what was typed (a
 * longer name's match beyond them); the caller ranks and filters what comes back. Each query is
 * asked once per opening, and answers from an earlier opening are never shown.
 */
export function usePeople(session: number | null, prefix: string): PeopleLookup {
  const [answers, setAnswers] = useState<Answers | null>(null);
  const lifetime = useRef<AbortController | null>(null);
  const asked = useRef(new Set<string>());
  useEffect(() => {
    const controller = new AbortController();
    lifetime.current = controller;
    return () => controller.abort();
  }, []);
  useEffect(() => {
    const controller = lifetime.current;
    if (session === null || !controller) return;
    for (const q of new Set(["", prefix])) {
      const key = `${session}:${q}`;
      if (asked.current.has(key)) continue;
      asked.current.add(key);
      const path = `/api/people?${new URLSearchParams({ q })}`;
      void apiGet(path, peopleViewSchema, controller.signal).then((result) => {
        if (controller.signal.aborted) return;
        const found = result.ok ? result.value.people : null;
        setAnswers((held) => ({
          session,
          byQuery: { ...(held?.session === session ? held.byQuery : {}), [q]: found },
        }));
      });
    }
  }, [session, prefix]);
  if (session === null || answers?.session !== session) return NONE;
  const base = answers.byQuery[""];
  if (base === null) return { people: [], status: "failed" };
  if (base === undefined) return NONE;
  const seen = new Set(base.map(({ id }) => id));
  const more = (answers.byQuery[prefix] ?? []).filter(({ id }) => !seen.has(id));
  return { people: [...base, ...more], status: "ready" };
}
