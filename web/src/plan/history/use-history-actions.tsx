import { useState } from "react";
import { useNavigate } from "react-router";

import { openHistoryDiff } from "@/plan/diff/open-diff";

import { RestoreDialog } from "./restore-dialog";
import type { HistoryComparison, HistoryRestore } from "./selection";

export function useHistoryActions(onRestored: () => void) {
  const navigate = useNavigate();
  const [target, setTarget] = useState<HistoryRestore | null>(null);
  const close = () => setTarget(null);
  return {
    onCompare: ({ path, from, to }: HistoryComparison) =>
      void navigate(openHistoryDiff(path, from, to)),
    onRestore: setTarget,
    dialog: target && (
      <RestoreDialog
        target={target}
        onClose={close}
        onRestored={() => {
          close();
          onRestored();
        }}
      />
    ),
  };
}
