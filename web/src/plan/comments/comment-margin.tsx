import { useAtomValue } from "jotai/react";
import { MessageSquare, MessageSquarePlus, X } from "lucide-react";
import {
  useEffect,
  useRef,
  useState,
  type MouseEvent,
  type ReactNode,
  type RefObject,
} from "react";

import { Button } from "@/components/ui/button";
import { useMediaQuery } from "@/lib/use-media-query";
import type { SummaryPassage, ThreadView } from "@/plan/api/schema-comments";
import type { DocView } from "@/plan/api/schema-files";
import { visibleControls } from "@/plan/chat/visible-controls";
import { repoRel } from "@/plan/files/address";
import { serverInfoAtom } from "@/plan/state/atoms";
import { ActionError } from "@/plan/ui/action-error";
import { HEADING_BUTTON } from "@/plan/ui/doc-heading";
import { plural } from "@/plan/ui/plural";

import { startThread } from "./api";
import { CommentSheet } from "./comment-sheet";
import { CommentComposer } from "./composer";
import { CommentsPanel } from "./document-comments";
import { useEditorComments } from "./editor-comments";
import { threadsAtPoint, usePassageUnderlines } from "./passage-underlines";
import { useCommentSelection } from "./selection-to-source";
import { useMarginThreads } from "./margin-threads";
import { ThreadQuote, useCommentAccess } from "./thread";
import { useThreadAction } from "./thread-action";

import "./comment-margin.css";

type Props = {
  doc: DocView;
  container?: RefObject<HTMLElement | null>;
  editor?: RefObject<HTMLElement | null>;
  children?: ReactNode;
};
type Active =
  | { kind: "threads"; ids?: string[]; top?: number }
  | { kind: "new"; passage: SummaryPassage | null };

function eligibleFeature(doc: DocView) {
  if (doc.feature !== null) return doc.feature;
  return doc.kind === "plan" || doc.kind === "brief" || doc.kind === "review" ? "" : null;
}

function NewComment({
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

function PassageMarkers({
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

function CommentToolbar({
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

function MarginPanel({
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

function useMarginNavigation(wide: boolean) {
  const [active, setActive] = useState<Active | null>(null);
  const [status, setStatus] = useState("");
  const countButton = useRef<HTMLButtonElement>(null);
  const opener = useRef<HTMLButtonElement | null>(null);
  const restoreFocus = () => {
    const target = opener.current?.isConnected ? opener.current : countButton.current;
    target?.focus({ preventScroll: true });
  };
  const close = () => {
    setActive(null);
    if (wide) restoreFocus();
  };
  const open = (next: Active, button: HTMLButtonElement) => {
    opener.current = button;
    setStatus("");
    setActive(next);
  };
  const posted = (thread: ThreadView) => {
    setActive({ kind: "threads", ids: [thread.id] });
    setStatus("Comment posted");
  };
  return { active, status, countButton, restoreFocus, close, open, posted };
}

function useMarginState({
  doc,
  container,
  editor,
  children,
  feature,
}: Props & { feature: string }) {
  const wide = useMediaQuery("(min-width: 900px)");
  const navigation = useMarginNavigation(wide);
  const { active, countButton, open } = navigation;
  const path = repoRel(doc.path);
  const access = useCommentAccess(feature);
  const comments = useMarginThreads(feature, path);
  const selection = useCommentSelection(
    container,
    path,
    doc.text,
    access.canComment && !doc.truncated,
  );
  const { positions, underlines } = usePassageUnderlines(
    container,
    comments.threads,
    path,
    doc.text,
    children,
  );
  const editorPassage = useEditorComments(editor, path, comments.threads, (id, marker) => {
    const root = editor?.current;
    const trigger = marker instanceof HTMLButtonElement ? marker : countButton.current;
    if (!root || !trigger) return;
    const top = Math.max(0, marker.getBoundingClientRect().top - root.getBoundingClientRect().top);
    open({ kind: "threads", ids: [id], top }, trigger);
  });
  const clickPassage = (event: MouseEvent<HTMLDivElement>) => {
    const target = event.target;
    if (
      event.detail !== 1 ||
      !(target instanceof Element) ||
      !container?.current?.contains(target) ||
      target.closest("a, button, input") ||
      document.getSelection()?.isCollapsed === false
    )
      return;
    const ids = threadsAtPoint(underlines.current, event.clientX, event.clientY);
    if (!ids.length || !countButton.current) return;
    open({ kind: "threads", ids }, countButton.current);
  };
  const openThreads = comments.threads.filter((thread) => thread.state === "open");
  const shown =
    active?.kind === "threads" && active.ids
      ? comments.threads.filter((thread) => active.ids?.includes(thread.id))
      : comments.threads;
  const top =
    active?.kind === "threads" && active.ids?.length === 1
      ? (active.top ?? positions.get(active.ids[0]!) ?? 0)
      : 0;
  return {
    ...navigation,
    wide,
    path,
    canComment: access.canComment,
    comments,
    selection,
    positions,
    openThreads,
    shown,
    top,
    clickPassage,
    editorPassage,
  };
}

function readingPassage(doc: DocView, thread: ThreadView) {
  const anchor = thread.anchors[0];
  if (
    thread.anchors.length !== 1 ||
    doc.truncated ||
    anchor?.doc_path !== repoRel(doc.path) ||
    anchor.placement !== "anchored" ||
    anchor.start === null ||
    anchor.end === null
  )
    return;
  const source = doc.text.replace(/\r\n?/g, "\n");
  if (anchor.end <= source.length) return source.slice(anchor.start, anchor.end);
}

function toolbarThreads(
  threads: ThreadView[],
  path: string,
  positions: ReadonlyMap<string, number>,
  editor: boolean,
) {
  return threads.filter((thread) =>
    editor
      ? !thread.anchors.some(
          (anchor) => anchor.doc_path === path && anchor.placement === "anchored",
        )
      : !positions.has(thread.id),
  );
}

function HostedMargin(props: Props & { feature: string }) {
  const margin = useMarginState(props);
  const { active, canComment, path, openThreads, positions, wide } = margin;
  const showing = active !== null && (active.kind === "threads" || canComment);
  const body =
    active?.kind === "new" && canComment ? (
      <NewComment
        path={path}
        feature={props.feature}
        passage={active.passage}
        close={margin.close}
        posted={margin.posted}
      />
    ) : (
      <CommentsPanel
        threads={margin.shown}
        path={path}
        focused={active?.kind === "threads" && !!active.ids}
        loading={margin.comments.loading}
        error={margin.comments.error}
        posted={!!margin.status}
        readPassage={(thread) =>
          thread.anchors.length !== 1
            ? undefined
            : props.editor
              ? margin.editorPassage(thread.id)
              : readingPassage(props.doc, thread)
        }
      />
    );
  const content = (
    <>
      <span role="status" className="sr-only">
        {margin.status}
      </span>
      {body}
    </>
  );
  const panel =
    wide && showing ? (
      <MarginPanel top={margin.top} close={margin.close}>
        {content}
      </MarginPanel>
    ) : null;
  return (
    <>
      <CommentToolbar
        path={path}
        count={openThreads.length}
        canComment={canComment}
        selection={margin.selection}
        countButton={margin.countButton}
        active={active}
        editor={!!props.editor}
        threads={toolbarThreads(openThreads, path, positions, !!props.editor)}
        onOpen={margin.open}
      />
      {props.editor ? (
        panel && <div className="col-start-2 row-start-2">{panel}</div>
      ) : (
        <div className="flex items-start">
          <div className="min-w-0 flex-1" onClick={margin.clickPassage}>
            {props.children}
          </div>
          <PassageMarkers
            threads={openThreads}
            positions={positions}
            path={path}
            active={active}
            onOpen={margin.open}
          />
          {panel}
        </div>
      )}
      {!wide && (
        <CommentSheet open={showing} onClose={margin.close} restoreFocus={margin.restoreFocus}>
          {content}
        </CommentSheet>
      )}
    </>
  );
}

export function CommentMargin(props: Props) {
  const hosted = useAtomValue(serverInfoAtom)?.hosted != null;
  const feature = eligibleFeature(props.doc);
  if (!hosted || feature === null) return <>{props.children}</>;
  return <HostedMargin key={props.doc.path} {...props} feature={feature} />;
}
