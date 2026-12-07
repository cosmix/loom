import { useAtomValue } from "jotai/react";
import { X } from "lucide-react";
import { useEffect, useRef } from "react";

import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import type { ThreadView } from "@/plan/api/schema-comments";
import type { DocView } from "@/plan/api/schema-files";
import { CommentsPanel } from "@/plan/comments/document-comments";
import { useMarginThreads } from "@/plan/comments/margin-threads";
import { useCommentAccess } from "@/plan/comments/thread";
import { openDocAtom } from "@/plan/files/atoms";
import { planRecordOffset } from "@/plan/files/plan/source-offset";
import { roleForFeatureAtom } from "@/plan/members/role-atoms";
import { ReviewPanel } from "@/plan/reviews/review-panel";
import { useReviewPanel } from "@/plan/reviews/state";
import { LoadState } from "@/plan/ui/load-state";

type DocumentPlace = { feature: string; path: string; onClose: () => void };

function rawOffset(text: string, offset: number) {
  let raw = offset;
  for (const { index } of text.matchAll(/\r\n/g)) {
    if (index >= raw) break;
    raw += 1;
  }
  return raw;
}

function passageBlock(doc: DocView, thread: ThreadView) {
  const blocks = [
    ...document.querySelectorAll<HTMLElement>(
      "main [data-doc-container] [data-src-start][data-src-end]",
    ),
  ];
  for (const anchor of thread.anchors) {
    if (anchor.doc_path !== doc.path || anchor.placement !== "anchored" || anchor.start === null)
      continue;
    const start = rawOffset(doc.text, anchor.start);
    const block = blocks.findLast((node) => {
      const offset = start - planRecordOffset(node);
      return Number(node.dataset.srcStart) <= offset && offset < Number(node.dataset.srcEnd);
    });
    if (block) return block;
  }
  return undefined;
}

function useShowPassage(doc: DocView | undefined, thread: ThreadView | undefined) {
  const shown = useRef(false);
  useEffect(() => {
    if (!doc || !thread || shown.current) return;
    // The source column resets its scroll when the document first loads.
    const frame = requestAnimationFrame(() => {
      const block = passageBlock(doc, thread);
      if (!block) return;
      block.scrollIntoView?.({ block: "center", behavior: "instant" });
      shown.current = true;
    });
    return () => cancelAnimationFrame(frame);
  }, [doc, thread]);
}

export function InboxThreadPlace({
  feature,
  path,
  thread: id,
  onClose,
}: DocumentPlace & { thread: string }) {
  const comments = useMarginThreads(feature, path);
  const { canComment } = useCommentAccess(feature);
  const thread = comments.threads.find((thread) => thread.id === id);
  const open = useAtomValue(openDocAtom);
  useShowPassage(open?.doc.path === path ? open.doc : undefined, thread);
  const header = useRef<HTMLHeadingElement>(null);
  useEffect(() => header.current?.focus({ preventScroll: true }), []);
  return (
    <aside
      aria-label="Comment thread"
      className="absolute inset-x-0 bottom-0 z-10 max-h-[45%] overflow-y-auto border-t border-border bg-background p-3 md:static md:w-80 md:max-h-none md:shrink-0 md:border-t-0 md:border-l"
    >
      <div className="mb-2 flex items-center justify-between gap-2">
        <h2 ref={header} tabIndex={-1} className="font-semibold">
          Comment thread
        </h2>
        <Button
          type="button"
          size="icon-sm"
          variant="ghost"
          aria-label="Close comment thread"
          onClick={onClose}
        >
          <X aria-hidden="true" />
        </Button>
      </div>
      <CommentsPanel
        focused
        canComment={canComment}
        path={path}
        threads={thread ? [thread] : []}
        loading={comments.loading}
        error={comments.error}
      />
    </aside>
  );
}

export function InboxReviewPlace({
  feature,
  path,
  onClose,
  restoreFocus,
}: DocumentPlace & { restoreFocus: () => void }) {
  const role = useAtomValue(roleForFeatureAtom)(feature) ?? "viewer";
  const { panel, error, refresh } = useReviewPanel(feature, path, true);
  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <DialogContent
        data-loom-plan
        aria-describedby={undefined}
        className="max-h-[85dvh] overflow-y-auto sm:max-w-xl"
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          restoreFocus();
        }}
      >
        <DialogTitle>Reviews</DialogTitle>
        {panel && <ReviewPanel panel={panel} feature={feature} role={role} refresh={refresh} />}
        {error && (
          <LoadState
            state="error"
            size="compact"
            title="Could not load reviews"
            message={error}
            action={{ label: "Retry", onClick: refresh }}
          />
        )}
        {!panel && !error && <LoadState state="loading" size="compact" title="Loading reviews" />}
      </DialogContent>
    </Dialog>
  );
}
