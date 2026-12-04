import { atom } from "jotai";
import { Square } from "lucide-react";
import { useAtomValue, useSetAtom, useStore } from "jotai/react";
import { useEffect, useState, type JSX } from "react";

import type { PressureRunView } from "@/plan/api/schema-pressure";
import { isHolderAtom, serverInfoAtom } from "@/plan/state/atoms";
import { ActionError } from "@/plan/ui/action-error";
import { DisabledReason } from "@/plan/ui/disabled-reason";
import { stopPressure } from "./use-pressure";

const STOP_CONFIRM =
  "Stop the pressure test? The plan keeps the edits made so far, and no record is written.";

/** Why the last Stop was refused. The button is in the head; the feed has the room to say it. */
const stopErrorAtom = atom<string | null>(null);

function useStopRun(ended: boolean) {
  const store = useStore();
  const holder = useAtomValue(isHolderAtom);
  const server = useAtomValue(serverInfoAtom);
  const setError = useSetAtom(stopErrorAtom);
  const [stopping, setStopping] = useState(false);
  // The refusal belongs to the run this button stops: it goes when the button does.
  useEffect(() => () => setError(null), [setError]);
  // A run that ends by itself leaves no Stop to have been refused.
  useEffect(() => {
    if (ended) setError(null);
  }, [ended, setError]);
  async function stop() {
    if (stopping || !store.get(isHolderAtom)) return;
    if (store.get(serverInfoAtom)?.read_only.length !== 0) return;
    if (!window.confirm(STOP_CONFIRM)) return;
    setError(null);
    setStopping(true);
    const result = await stopPressure();
    // A stop the server took stays pending until the run's end frame removes this control.
    if (result.ok) return;
    setStopping(false);
    setError(result.message);
  }
  return { writable: holder && server?.read_only.length === 0, stopping, stop };
}

/**
 * Stop, at the head's side while the run is live: the hearth's secondary pill with a filled
 * square, for the browser that holds authoring on a writable server. It ends the whole run. Key
 * it by the run's start, so a new run gets a button that is not still stopping.
 */
export function StopRunButton({ run }: { run: PressureRunView }): JSX.Element | null {
  const { writable, stopping, stop } = useStopRun(run.ended !== null);
  if (!writable || run.ended !== null) return null;
  return (
    <DisabledReason
      reason={null}
      busy={stopping}
      shape="pill"
      onClick={() => {
        void stop();
      }}
    >
      <Square
        aria-hidden="true"
        fill="currentColor"
        strokeWidth={0}
        className="chat-stop-mark text-(--tone-blocked)"
      />
      {stopping ? "Stopping…" : "Stop"}
    </DisabledReason>
  );
}

/** The refused Stop's reason, as an alert at the feed's foot. */
export function StopRunError(): JSX.Element | null {
  const error = useAtomValue(stopErrorAtom);
  return error === null ? null : <ActionError message={error} />;
}
