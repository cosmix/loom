import { lazy, Suspense, useState } from "react";

import { ErrorBoundary } from "@/aurora-ui/feedback/ErrorBoundary";
import { LoadState } from "@/plan/ui/load-state";

// The room's transcript, chats list and composer are a separate chunk, mounted by the hosted and the
// solo panel alike on every feature screen, so plan.js does not carry them. A feature's panel opens
// on the list or the new chat, so the body says it is loading and says when it failed; revisit
// this split if the first paint below the head must not wait for the chunk.
const load = () => lazy(() => import("./room-content"));

/**
 * The hosted panel's body below its head. It shows a loading state while the chunk arrives, and a
 * failure with Retry when the chunk or the body fails; Retry mounts the body again with a new
 * import. A browser that keeps a failed module fetch can fail the chunk again until the page is
 * reloaded, and the failure then stays shown.
 */
export function RoomContentChunk({ feature }: { feature: string }) {
  const [attempt, setAttempt] = useState({ count: 0, Content: load() });
  const retry = () => setAttempt(({ count }) => ({ count: count + 1, Content: load() }));
  return (
    <ErrorBoundary
      resetKey={String(attempt.count)}
      fallback={
        <LoadState
          state="error"
          size="compact"
          title="Chats did not load"
          action={{ label: "Retry", onClick: retry }}
        />
      }
    >
      <Suspense fallback={<LoadState state="loading" size="compact" title="Loading chats…" />}>
        <attempt.Content feature={feature} />
      </Suspense>
    </ErrorBoundary>
  );
}
