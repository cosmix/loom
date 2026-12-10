import { useAtomValue } from "jotai/react";
import { useEffect, useState } from "react";

import type { Turn } from "@/plan/api/schema-chat";
import { getTurnSections, type TurnSectionsResponse } from "@/plan/review/api";
import { connectionEpochAtom } from "@/plan/state/atoms";
import { snapshotAtom } from "./model";

type Options = {
  /** The session that holds the turn, when the caller knows it; otherwise the snapshot decides. */
  sessionId?: string;
  /** False skips the request, for a caller that does not draw the files. */
  enabled?: boolean;
};

export function useTurnSections(turn: Turn, { sessionId, enabled = true }: Options = {}) {
  const snapshot = useAtomValue(snapshotAtom);
  const epoch = useAtomValue(connectionEpochAtom);
  const session = sessionId ?? snapshot.session?.id;
  const [result, setResult] = useState<{
    key: string;
    files?: TurnSectionsResponse["files"];
    error?: string;
  } | null>(null);
  const key = `${session}/${turn.id}/${epoch}/${turn.open}`;
  useEffect(() => {
    if (!enabled || turn.open || !session) return;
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
  }, [enabled, session, turn.id, turn.open, key]);
  return { result: result?.key === key ? result : null, session };
}
