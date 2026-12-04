import { useAtomValue } from "jotai";
import type { JSX } from "react";

import { PressureDialog } from "@/plan/chat/pressure/pressure-dialog";
import { RunDialog } from "@/plan/run/run-dialog";
import { serverInfoAtom } from "@/plan/state/atoms";

/** The pressure and run dialogs; `handoff-mounts.tsx` loads this module as its own chunk. */
export function HandoffDialogs(): JSX.Element | null {
  if (useAtomValue(serverInfoAtom)?.hosted != null) return null;
  return (
    <>
      <PressureDialog />
      <RunDialog />
    </>
  );
}
