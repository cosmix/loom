import { useEffect, useState, type JSX } from "react";

import type { ApiResult } from "@/plan/api/client";
import { visibleControls } from "@/plan/chat/visible-controls";
import { DiffView } from "@/plan/diff/diff-view";
import { fetchDoc } from "@/plan/files/api";
import { LoadState } from "@/plan/ui/load-state";

import { getAtCommit } from "./api";

type Comparison = { before: string | null; after: string | null };

/** The section at `commit` against the file now; a file gone now reads as empty. */
export function BuiltDiff({ section, commit }: { section: string; commit: string }): JSX.Element {
  const [load, setLoad] = useState<ApiResult<Comparison> | null>(null);
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    let active = true;
    setLoad(null);
    void Promise.all([getAtCommit(commit, section), fetchDoc(section)]).then(([before, after]) => {
      if (!active) return;
      if (!before.ok) setLoad(before);
      else if (!after.ok && after.status !== 404) setLoad(after);
      else
        setLoad({
          ok: true,
          value: { before: before.value.text, after: after.ok ? after.value.text : null },
        });
    });
    return () => {
      active = false;
    };
  }, [section, commit, attempt]);
  if (!load) return <LoadState state="loading" title="Loading the build comparison" />;
  if (!load.ok)
    return (
      <LoadState
        state="error"
        title="The comparison did not load"
        message={visibleControls(load.message)}
        action={{ label: "Retry", onClick: () => setAttempt((n) => n + 1) }}
      />
    );
  return <DiffView path={section} before={load.value.before} after={load.value.after} />;
}
