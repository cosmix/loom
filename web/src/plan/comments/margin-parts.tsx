import { MessageSquare, MessageSquarePlus, X } from "lucide-react";
import { useEffect, useRef, type ReactNode, type RefObject } from "react";

import { Button } from "@/components/ui/button";
import type { SummaryPassage, ThreadView } from "@/plan/api/schema-comments";
import { visibleControls } from "@/plan/chat/visible-controls";
import { ActionError } from "@/plan/ui/action-error";
import { HEADING_BUTTON } from "@/plan/ui/doc-heading";
import { plural } from "@/plan/ui/plural";

import { startThread } from "./api";
import { CommentComposer } from "./composer";
import type { Active } from "./margin-navigation";
import { ThreadQuote } from "./thread";
import { useThreadAction } from "./thread-action";

export function NewComment({
  path,
  feature,
  passage,
  close,
  posted,
}: {
  path: string;
  feature: string;
  passage: SummaryPassage | null;
  close: () => void;
  posted: (thread: ThreadView) => void;
}) {
  const action = useThreadAction(feature);
  return (
    <div className="grid gap-2 text-sm">
      {passage && <ThreadQuote quote={passage.quote} />}
      <CommentComposer
        label={passage ? "Comment on passage" : "Comment on document"}
        submitLabel="Post comment"
        busy={action.busy}
        onCancel={close}
        onSubmit={(body) =>
          void action.run(
            () =>
              startThread({
                feature,
                doc_path: path,
                kind: passage ? "passage" : "document",
                anchors: passage ? [passage] : [],
                body,
              }),
            "Comment posted",
            (thread) => {
              if (thread) posted(thread);
            },
          )
        }
      />
      {action.error && <ActionError message={action.error} />}
    </div>
  );
}

function Marker({
  thread,
  path,
  active,
  onOpen,
}: {
  thread: ThreadView;
  path: string;
  active: boolean;
  onOpen: (active: Active, button: HTMLButtonElement) => void;
}) {
  const local = thread.anchors.filter((anchor) => anchor.doc_path === path);
  const quote = (local.find((anchor) => anchor.placement === "anchored") ?? local[0])?.quote;
  const label =
    thread.placement === "passage_removed"
      ? "Passage removed"
      : thread.placement === "document_removed"
        ? "Document removed"
        : quote
          ? visibleControls(quote.slice(0, 100))
          : "Document comment";
  return (
    <Button
      type="button"
      size="icon-sm"
      variant={active ? "secondary" : "ghost"}
      aria-label={`Open comment thread · ${label}`}
      aria-expanded={active}
      onClick={(event) => onOpen({ kind: "threads", ids: [thread.id] }, event.currentTarget)}
    >
      <MessageSquare aria-hidden="true" size={15} />
    </Button>
  );
}

export function PassageMarkers({
  threads,
  positions,
  path,
  active,
  onOpen,
}: {
  threads: ThreadView[];
  positions: ReadonlyMap<string, number>;
  path: string;
  active: Active | null;
  onOpen: (active: Active, button: HTMLButtonElement) => void;
}) {
  const marked = threads
    .flatMap((thread) => {
      const top = positions.get(thread.id);
      return top === undefined ? [] : [{ thread, top }];
    })
    .sort((a, b) => a.top - b.top);
  let bottom = 0;
  if (!marked.length) return null;
  return (
    <div className="w-9 shrink-0" aria-label="Passage comments" role="group">
      {marked.map(({ thread, top }) => {
        const gap = Math.max(0, top - bottom);
        bottom += gap + 32;
        return (
          <div className="h-8" key={thread.id} style={{ marginTop: gap }}>
            <Marker
              thread={thread}
              path={path}
              active={active?.kind === "threads" && active.ids?.includes(thread.id) === true}
              onOpen={onOpen}
            />
          </div>
        );
      })}
    </div>
  );
}

type ToolbarProps = {
  threads: ThreadView[];
  count: number;
  path: string;
  canComment: boolean;
  selection: SummaryPassage | null;
  countButton: RefObject<HTMLButtonElement | null>;
  active: Active | null;
  editor?: boolean;
  onOpen: (active: Active, button: HTMLButtonElement) => void;
};

export function CommentToolbar({
  threads,
  count,
  path,
  canComment,
  selection,
  countButton,
  active,
  editor,
  onOpen,
}: ToolbarProps) {
  return (
    <div
      className={`flex flex-wrap items-center gap-1 px-6 pb-2${selection ? " sticky top-0 z-10 bg-background" : ""}${editor ? " col-span-full row-start-1 pt-2" : ""}`}
      role="group"
      aria-label="Document comments"
    >
      <button
        type="button"
        {...HEADING_BUTTON}
        ref={countButton}
        aria-expanded={active?.kind === "threads" && active.ids === undefined}
        onClick={(event) => onOpen({ kind: "threads" }, event.currentTarget)}
      >
        <MessageSquare aria-hidden="true" />
        {plural(count, "open comment")}
      </button>
      {canComment && (
        <button
          type="button"
          {...HEADING_BUTTON}
          onClick={(event) => onOpen({ kind: "new", passage: null }, event.currentTarget)}
        >
          <MessageSquarePlus aria-hidden="true" />
          Comment on document
        </button>
      )}
      {selection && (
        <button
          type="button"
          {...HEADING_BUTTON}
          onMouseDown={(event) => event.preventDefault()}
          onClick={(event) => onOpen({ kind: "new", passage: selection }, event.currentTarget)}
        >
          <MessageSquarePlus aria-hidden="true" />
          Comment
        </button>
      )}
      {threads.map((thread) => (
        <Marker
          key={thread.id}
          thread={thread}
          path={path}
          active={active?.kind === "threads" && active.ids?.includes(thread.id) === true}
          onOpen={onOpen}
        />
      ))}
    </div>
  );
}

export function MarginPanel({
  top,
  close,
  children,
}: {
  top: number;
  close: () => void;
  children: ReactNode;
}) {
  const heading = useRef<HTMLHeadingElement>(null);
  const panel = useRef<HTMLElement>(null);
  useEffect(() => {
    if (!panel.current?.contains(document.activeElement)) {
      heading.current?.focus({ preventScroll: true });
    }
  }, []);
  return (
    <aside
      ref={panel}
      aria-label="Comments"
      className="w-[clamp(12rem,24vw,19rem)] shrink-0 pr-3"
      style={{ paddingTop: top }}
    >
      <div className="rounded-lg border border-hairline bg-background p-3">
        <div className="mb-2 flex items-center justify-between gap-1">
          <h2 className="font-medium outline-none" ref={heading} tabIndex={-1}>
            Comments
          </h2>
          <Button
            type="button"
            size="icon-sm"
            variant="ghost"
            aria-label="Close comments"
            onClick={close}
          >
            <X aria-hidden="true" size={16} />
          </Button>
        </div>
        {children}
      </div>
    </aside>
  );
}
