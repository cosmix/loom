import { useCallback, useEffect, useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import type { ApiResult } from "@/plan/api/client";
import { ActionError } from "@/plan/ui/action-error";
import { LoadState } from "@/plan/ui/load-state";

type Page<T> = { feature: string; versions: T[]; more: boolean };
type ReadPage<T> = (before: string | undefined, signal: AbortSignal) => Promise<ApiResult<Page<T>>>;
type PageState<T> = {
  feature: string;
  entries: T[];
  more: boolean;
  loading: boolean;
  error?: string;
};

export function useHistoryPages<T>(read: ReadPage<T>, cursorOf: (entry: T) => string) {
  const request = useRef<AbortController | null>(null);
  const [state, setState] = useState<PageState<T>>({
    feature: "",
    entries: [],
    more: false,
    loading: true,
  });

  const load = useCallback(
    async (before?: string) => {
      if (request.current) return;
      const controller = new AbortController();
      request.current = controller;
      setState((previous) => ({ ...previous, loading: true, error: undefined }));
      const result = await read(before, controller.signal);
      if (controller.signal.aborted) return;
      request.current = null;
      setState((previous) => {
        if (!result.ok) return { ...previous, loading: false, error: result.message };
        const { feature, versions, more } = result.value;
        const last = versions.at(-1);
        return {
          feature,
          entries: before === undefined ? versions : [...previous.entries, ...versions],
          more: more && last !== undefined && cursorOf(last) !== before,
          loading: false,
        };
      });
    },
    [read, cursorOf],
  );

  useEffect(() => {
    void load();
    return () => {
      request.current?.abort();
      request.current = null;
    };
  }, [load]);

  const last = state.entries.at(-1);
  const before = last === undefined ? undefined : cursorOf(last);
  const loadMore = useCallback(() => void load(before), [load, before]);
  return { ...state, loadMore };
}

type PagingProps = {
  more: boolean;
  loading: boolean;
  error?: string;
  loadMore: () => void;
};

export function HistoryPaging({ more, loading, error, loadMore }: PagingProps) {
  const button = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (!button.current || !more || loading || error || typeof IntersectionObserver === "undefined")
      return;
    const observer = new IntersectionObserver(
      ([entry]) => {
        if (entry?.isIntersecting) loadMore();
      },
      { rootMargin: "0px 0px 96px 0px" },
    );
    observer.observe(button.current);
    return () => observer.disconnect();
  }, [more, loading, error, loadMore]);

  if (!more && !error) return null;
  return (
    <div className="history-paging">
      {error && <ActionError title="Could not load more versions" message={error} />}
      <Button
        ref={button}
        type="button"
        data-look="secondary"
        className="plan-button"
        disabled={loading}
        onClick={loadMore}
      >
        {loading ? "Loading older versions…" : error ? "Retry" : "Load older versions"}
      </Button>
    </div>
  );
}

export function HistoryLoadState({
  loading,
  error,
  loadMore,
  compact = false,
}: Omit<PagingProps, "more"> & { compact?: boolean }) {
  return (
    <LoadState
      size={compact ? "compact" : "page"}
      state={loading ? "loading" : error ? "error" : "empty"}
      title={loading ? "Loading history" : error ? "Could not load history" : "No versions yet"}
      message={error}
      action={error ? { label: "Retry", onClick: loadMore } : undefined}
    />
  );
}
