import { useAtomValue, useStore } from "jotai";
import { lazy, useEffect, type JSX } from "react";

import { installPressureSubscription } from "@/plan/chat/pressure/use-pressure";
import { registerPressureOfferAction } from "@/plan/offers/actions-pressure";
import { registerRunOfferAction } from "@/plan/offers/actions-run";
import { fetchRunState, installRunSubscription } from "@/plan/run/use-run";
import { serverInfoAtom } from "@/plan/state/atoms";
import { OptionalChunk } from "@/plan/ui/optional-chunk";

// The dialogs are a separate chunk, fetched after the header renders: they open only on an offer
// or a handoff, and their steps and diagrams kept plan.js over vite's 500 kB chunk warning.
// Revisit if a dialog must open before the chunk arrives.
const HandoffDialogs = lazy(() =>
  import("@/plan/run/handoff-dialogs").then((module) => ({ default: module.HandoffDialogs })),
);

export function HandoffMounts(): JSX.Element | null {
  const server = useAtomValue(serverInfoAtom);
  const store = useStore();
  useEffect(() => {
    let dispose: (() => void) | undefined;
    const sync = () => {
      const server = store.get(serverInfoAtom);
      if (server === null || server.hosted != null) {
        dispose?.();
        dispose = undefined;
        return;
      }
      if (dispose) return;
      const cleanups = [
        installPressureSubscription(store),
        installRunSubscription(store),
        registerPressureOfferAction(store),
        registerRunOfferAction(store),
      ];
      dispose = () => cleanups.forEach((cleanup) => cleanup());
      void fetchRunState(store);
    };
    // The hello gives us the mode before the socket replays solo run and pressure frames.
    const stop = store.sub(serverInfoAtom, sync);
    sync();
    return () => {
      stop();
      dispose?.();
    };
  }, [store]);
  if (server === null || server.hosted != null) return null;
  return (
    <OptionalChunk>
      <HandoffDialogs />
    </OptionalChunk>
  );
}
