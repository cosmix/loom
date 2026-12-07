import { type MouseEvent, type ReactNode, type RefObject } from "react";

import { useMediaQuery } from "@/lib/use-media-query";
import type { ThreadView } from "@/plan/api/schema-comments";
import type { DocView } from "@/plan/api/schema-files";
import { repoRel } from "@/plan/files/address";

import { CommentSheet } from "./comment-sheet";
import { CommentsPanel } from "./document-comments";
import { useEditorComments } from "./editor-comments";
import { useMarginThreads } from "./margin-threads";
import { useMarginNavigation, type Active } from "./margin-navigation";
import { CommentToolbar, MarginPanel, NewComment, PassageMarkers } from "./margin-parts";
import { threadsAtPoint, usePassageUnderlines } from "./passage-underlines";
import { useCommentSelection } from "./selection-to-source";
import { useCommentAccess } from "./thread";

export type MarginProps = {
  doc: DocView;
  container?: RefObject<HTMLElement | null>;
  editor?: RefObject<HTMLElement | null>;
  children?: ReactNode;
};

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

type Open = (next: Active, button: HTMLButtonElement) => void;

/** Opens the thread under a click on underlined reading text. */
function usePassageClick(
  container: RefObject<HTMLElement | null> | undefined,
  underlines: ReturnType<typeof usePassageUnderlines>["underlines"],
  countButton: RefObject<HTMLButtonElement | null>,
  open: Open,
) {
  return (event: MouseEvent<HTMLDivElement>) => {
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
}

function editorOpener(
  editor: RefObject<HTMLElement | null> | undefined,
  countButton: RefObject<HTMLButtonElement | null>,
  open: Open,
) {
  return (id: string, marker: HTMLElement) => {
    const root = editor?.current;
    const trigger = marker instanceof HTMLButtonElement ? marker : countButton.current;
    if (!root || !trigger) return;
    const top = Math.max(0, marker.getBoundingClientRect().top - root.getBoundingClientRect().top);
    open({ kind: "threads", ids: [id], top }, trigger);
  };
}

function shownThreads(active: Active | null, threads: ThreadView[]) {
  return active?.kind === "threads" && active.ids
    ? threads.filter((thread) => active.ids?.includes(thread.id))
    : threads;
}

function panelTop(active: Active | null, positions: ReadonlyMap<string, number>) {
  return active?.kind === "threads" && active.ids?.length === 1
    ? (active.top ?? positions.get(active.ids[0]!) ?? 0)
    : 0;
}

function useMarginState({
  doc,
  container,
  editor,
  children,
  feature,
}: MarginProps & { feature: string }) {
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
  const editorPassage = useEditorComments(
    editor,
    path,
    comments.threads,
    editorOpener(editor, countButton, open),
  );
  const clickPassage = usePassageClick(container, underlines, countButton, open);
  return {
    ...navigation,
    wide,
    path,
    canComment: access.canComment,
    comments,
    selection,
    positions,
    openThreads: comments.threads.filter((thread) => thread.state === "open"),
    shown: shownThreads(active, comments.threads),
    top: panelTop(active, positions),
    clickPassage,
    editorPassage,
  };
}

type Margin = ReturnType<typeof useMarginState>;

function MarginBody({
  margin,
  props,
}: {
  margin: Margin;
  props: MarginProps & { feature: string };
}) {
  const { active, canComment, path } = margin;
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
        canComment={canComment}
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
  return (
    <>
      <span role="status" className="sr-only">
        {margin.status}
      </span>
      {body}
    </>
  );
}

export default function HostedMargin(props: MarginProps & { feature: string }) {
  const margin = useMarginState(props);
  const { active, canComment, path, openThreads, positions, wide } = margin;
  const showing = active !== null && (active.kind === "threads" || canComment);
  const content = <MarginBody margin={margin} props={props} />;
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
