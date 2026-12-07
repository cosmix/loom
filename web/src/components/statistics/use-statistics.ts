import { useAtomValue } from "jotai/react";
import { useCallback, useEffect, useRef, useState } from "react";

import type { GlobalStats, StatisticsClient } from "@/api/statistics";
import { planStatsAtom } from "@/components/plan-overview/plan-stats-atom";

export interface StatisticsState {
  /// "loading" while any read runs, also over data that is already on screen.
  status: "loading" | "ready" | "error";
  /// The last good read; a reload or a failed reload leaves it in place.
  data: GlobalStats | null;
  /// When `data` arrived.
  readAt: Date | null;
  error: Error | null;
}

const INITIAL: StatisticsState = { status: "loading", data: null, readAt: null, error: null };

export function useStatistics(client: StatisticsClient): StatisticsState & { reload: () => void } {
  const [state, setState] = useState<StatisticsState>(INITIAL);
  const [attempt, setAttempt] = useState(0);
  const reload = useCallback(() => setAttempt((count) => count + 1), []);

  useEffect(() => {
    const controller = new AbortController();
    setState((current) => ({ ...current, status: "loading", error: null }));
    client.load(controller.signal).then(
      (data) => {
        if (controller.signal.aborted) return;
        setState({ status: "ready", data, readAt: new Date(), error: null });
      },
      (reason: unknown) => {
        if (controller.signal.aborted) return;
        const error = reason instanceof Error ? reason : new Error(String(reason));
        setState((current) => ({ ...current, status: "error", error }));
      },
    );
    return () => controller.abort();
  }, [client, attempt]);

  // A record appearing means the daemon has just archived a plan.
  const finished = useAtomValue(planStatsAtom) !== null;
  const wasFinished = useRef(finished);
  useEffect(() => {
    if (finished && !wasFinished.current) reload();
    wasFinished.current = finished;
  }, [finished, reload]);

  return { ...state, reload };
}
