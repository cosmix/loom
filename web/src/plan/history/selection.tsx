import { useEffect, useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import { ActionError } from "@/plan/ui/action-error";
import { BusyText } from "@/plan/ui/busy-text";

import { fetchHistory, type VersionView } from "./api";

export interface HistoryComparison {
  path: string;
  from: string;
  to: string;
}

export interface HistoryRestore {
  path: string;
  version: string;
}

export interface HistoryActions {
  onCompare?: (comparison: HistoryComparison) => void;
  onRestore?: (restore: HistoryRestore) => void;
}

async function previousVersion(path: string, version: VersionView, signal: AbortSignal) {
  // A page cursor skips the entire burst. Check its individual saves first.
  if (version.id !== version.group) {
    const group = await fetchHistory(path, { group: version.group }, signal);
    if (!group.ok) return { error: group.message };
    const index = group.value.versions.findIndex(({ id }) => id === version.id);
    const previous = index < 0 ? undefined : group.value.versions[index + 1];
    if (previous) return { version: previous };
  }
  const older = await fetchHistory(path, { before: version.id }, signal);
  if (!older.ok) return { error: older.message };
  return older.value.versions[0]
    ? { version: older.value.versions[0] }
    : { error: "There is no earlier version to compare." };
}

function useCompareSelection(
  path: string,
  selected: VersionView[],
  onCompare?: HistoryActions["onCompare"],
) {
  const request = useRef<AbortController | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const [newest, oldest] = selected;

  useEffect(() => () => request.current?.abort(), []);

  async function compare() {
    if (!onCompare || !newest || request.current) return;
    if (oldest) {
      onCompare({ path, from: oldest.id, to: newest.id });
      return;
    }
    const controller = new AbortController();
    request.current = controller;
    setBusy(true);
    setError(undefined);
    const result = await previousVersion(path, newest, controller.signal);
    if (controller.signal.aborted) return;
    request.current = null;
    setBusy(false);
    if (result.version) onCompare({ path, from: result.version.id, to: newest.id });
    else setError(result.error);
  }

  return { busy, error, compare };
}

type HistorySelectionProps = HistoryActions & {
  path: string;
  selected: VersionView[];
  canRestore: boolean;
  onClear: () => void;
};

export function HistorySelection(props: HistorySelectionProps) {
  const { path, selected, canRestore, onCompare, onRestore, onClear } = props;
  const [newest, oldest] = selected;
  const { busy, error, compare } = useCompareSelection(path, selected, onCompare);

  return (
    <div className="history-selection">
      <div className="history-controls" role="group" aria-label="Version actions">
        <Button
          type="button"
          className="plan-button"
          data-look="secondary"
          onClick={() => void compare()}
          disabled={!newest || !onCompare || busy}
          aria-busy={busy}
        >
          {busy ? <BusyText>Finding earlier version…</BusyText> : "Compare"}
        </Button>
        <Button
          type="button"
          className="plan-button"
          data-look="quiet"
          disabled={!newest || !!oldest || !onCompare || busy}
          onClick={() => onCompare?.({ path, from: newest.id, to: "current" })}
        >
          Compare with current
        </Button>
        {canRestore && (
          <Button
            type="button"
            className="plan-button"
            data-look="quiet"
            disabled={!newest || !!oldest || !onRestore || busy}
            onClick={() => onRestore?.({ path, version: newest.id })}
          >
            Restore
          </Button>
        )}
        {newest && (
          <Button type="button" className="plan-button" data-look="quiet" onClick={onClear}>
            Clear selection ({selected.length})
          </Button>
        )}
      </div>
      {error && <ActionError message={error} />}
    </div>
  );
}
