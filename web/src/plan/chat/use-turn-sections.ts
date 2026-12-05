import { useAtomValue } from "jotai/react";
import { useEffect, useState } from "react";

import type { Turn } from "@/plan/api/schema-chat";
import { getTurnSections, type TurnSectionsResponse } from "@/plan/review/api";
import { connectionEpochAtom } from "@/plan/state/atoms";
import { snapshotAtom } from "./model";

export function useTurnSections(turn: Turn) {
  const snapshot = useAtomValue(snapshotAtom);
  const epoch = useAtomValue(connectionEpochAtom);
  const matches = (entry: Turn) => entry.id === turn.id && entry.started_at === turn.started_at;
  // Turn ids and start times can repeat across sessions, so object identity decides first.
  const session = snapshot.turns.includes(turn)
    ? snapshot.session?.id
    : snapshot.previous?.turns.includes(turn)
      ? snapshot.previous.session.id
      : snapshot.turns.some(matches)
        ? snapshot.session?.id
        : snapshot.previous?.turns.some(matches)
          ? snapshot.previous.session.id
          : snapshot.session?.id;
  const [result, setResult] = useState<{
    key: string;
    files?: TurnSectionsResponse["files"];
    error?: string;
  } | null>(null);
  const key = `${session}/${turn.id}/${epoch}/${turn.open}`;
  useEffect(() => {
    if (turn.open || !session) return;
    let live = true;
    void getTurnSections(session, turn.id).then((response) => {
      if (live)
        setResult(
          response.ok ? { key, files: response.value.files } : { key, error: response.message },
        );
    });
    return () => {
      live = false;
    };
  }, [session, turn.id, turn.open, key]);
  return { result: result?.key === key ? result : null, session };
}
