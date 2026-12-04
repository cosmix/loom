import type { LiveDocHandle } from "./provider";

/** Follow replacements for one holder and close the current handle when it leaves. */
export function followLiveDoc(
  initial: LiveDocHandle,
  onHandle: (next: LiveDocHandle, isCurrent: () => boolean) => void,
): () => void {
  let live: LiveDocHandle | null = null;
  let unsubscribe: (() => void) | undefined;
  function follow(next: LiveDocHandle) {
    unsubscribe?.();
    live = next;
    unsubscribe = next.onReplaced((replacement) => {
      if (live === next) follow(replacement);
    });
    onHandle(next, () => live === next);
  }
  follow(initial);
  return () => {
    unsubscribe?.();
    const current = live;
    live = null;
    current?.close();
  };
}
