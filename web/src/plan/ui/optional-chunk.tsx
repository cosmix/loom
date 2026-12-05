import { Suspense, type ReactNode } from "react";

import { ErrorBoundary } from "@/aurora-ui/feedback/ErrorBoundary";

/**
 * Mounts a lazy component that the screen can do without (a dialog fetched after first paint).
 * `fallback` (nothing by default) shows while its chunk loads and if the chunk fails: the shell's
 * own boundary would otherwise replace the whole planner with an error card for a missing dialog.
 */
export function OptionalChunk({
  children,
  fallback = null,
}: {
  children: ReactNode;
  fallback?: ReactNode;
}) {
  return (
    <ErrorBoundary fallback={fallback}>
      <Suspense fallback={fallback}>{children}</Suspense>
    </ErrorBoundary>
  );
}
