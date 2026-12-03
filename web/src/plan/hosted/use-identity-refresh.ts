import { useAtomValue, useSetAtom } from "jotai/react";
import { useEffect } from "react";

import { serverInfoAtom, signedOutAtom } from "@/plan/state/atoms";

const REFRESH_INTERVAL_MS = 2 * 60 * 1000;

export function useIdentityRefresh(): void {
  const refresh = useAtomValue(serverInfoAtom)?.hosted?.open === false;
  const setSignedOut = useSetAtom(signedOutAtom);

  useEffect(() => {
    if (!refresh) return;
    let active = true;
    const timer = window.setInterval(async () => {
      try {
        const response = await fetch("/api/me", { redirect: "manual" });
        if (active && (response.status === 401 || response.type === "opaqueredirect")) {
          setSignedOut(true);
        }
      } catch {
        // The proxy or planner can be temporarily unavailable. Try again on the next tick.
      }
    }, REFRESH_INTERVAL_MS);
    return () => {
      active = false;
      window.clearInterval(timer);
    };
  }, [refresh, setSignedOut]);
}
