import { useStore } from "jotai/react";
import { useRef, useState } from "react";

import type { ApiResult } from "@/plan/api/client";
import type { ThreadView } from "@/plan/api/schema-comments";

import { applyCommentsMessageAtom, commentsByFeatureAtom } from "./state";

export function useThreadAction(feature: string, id?: string) {
  const store = useStore();
  const pending = useRef(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const [status, setStatus] = useState("");

  async function run(
    request: () => Promise<ApiResult<{ thread: ThreadView | null }>>,
    done: string,
    onSuccess?: (thread: ThreadView | null) => void,
  ) {
    if (pending.current) return;
    const current = () => store.get(commentsByFeatureAtom).get(feature)?.threads;
    const before = current();
    pending.current = true;
    setBusy(true);
    setError(undefined);
    setStatus("");
    try {
      const result = await request();
      if (!result.ok) {
        setError(result.message);
        return;
      }
      const { thread } = result.value;
      const key = thread?.id ?? id;
      // Preserve a newer push received while the request was in flight.
      if (key !== undefined && before?.get(key) === current()?.get(key)) {
        store.set(
          applyCommentsMessageAtom,
          thread
            ? { type: "comments", event: "thread", feature, thread }
            : { type: "comments", event: "thread_gone", feature, id: key },
        );
      }
      setStatus(done);
      onSuccess?.(thread);
    } finally {
      pending.current = false;
      setBusy(false);
    }
  }

  return { busy, error, status, run };
}
