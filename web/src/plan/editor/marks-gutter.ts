import { Compartment, RangeSet, StateEffect, StateField } from "@codemirror/state";
import { Decoration, EditorView, GutterMarker, gutter, type DecorationSet } from "@codemirror/view";

import { visibleControls } from "@/plan/chat/visible-controls";

// The plan-validation gutter of the source editor: a dot beside each marked line. It lives
// outside the mode compartment, so the markers show in live preview and in source.
class MarkedLine extends GutterMarker {
  override elementClass = "cm-marked-line";
  override toDOM(): Node {
    const dot = document.createElement("span");
    dot.className = "cm-line-mark";
    dot.textContent = "●";
    return dot;
  }
}

const markedLine = new MarkedLine();

/** Replaces the marked 1-based lines. */
export const setMarks = StateEffect.define<readonly number[]>();

export const marksField = StateField.define<readonly number[]>({
  create: () => [],
  update(value, transaction) {
    for (const effect of transaction.effects) if (effect.is(setMarks)) return effect.value;
    return value;
  },
});

export const marksGutter = gutter({
  class: "cm-mark-gutter",
  markers(view) {
    const { doc } = view.state;
    const lines = [...new Set(view.state.field(marksField))]
      .filter((line) => Number.isInteger(line) && line >= 1 && line <= doc.lines)
      .sort((a, b) => a - b);
    return RangeSet.of(lines.map((line) => markedLine.range(doc.line(line).from)));
  },
});

// Passage decorations and thread buttons for hosted comments.
export type EditorCommentRange = { id: string; from: number; to: number; quote: string };
type OpenThread = (id: string, marker: HTMLElement) => void;

const editorAttribute = "data-comment-editor";
const threadAttribute = "data-comment-thread";
const comments = new Compartment();
export const setCommentMarks = StateEffect.define<readonly EditorCommentRange[]>();

export const commentMarks = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(marks, transaction) {
    for (const effect of transaction.effects) {
      if (!effect.is(setCommentMarks)) continue;
      return Decoration.set(
        effect.value.flatMap(({ id, from, to, quote }) =>
          from >= 0 && from < to && to <= transaction.newDoc.length
            ? [
                Decoration.mark({
                  class: "cm-comment-passage",
                  attributes: { [threadAttribute]: id },
                  id,
                  quote,
                }).range(from, to),
              ]
            : [],
        ),
        true,
      );
    }
    return marks.map(transaction.changes);
  },
  provide: (field) => EditorView.decorations.from(field),
});

class CommentMarker extends GutterMarker {
  readonly ranges: readonly EditorCommentRange[];
  readonly open: OpenThread;

  constructor(ranges: readonly EditorCommentRange[], open: OpenThread) {
    super();
    this.ranges = ranges;
    this.open = open;
  }

  override eq(other: CommentMarker) {
    return (
      this.ranges.length === other.ranges.length &&
      this.ranges.every(
        ({ id, quote }, index) =>
          id === other.ranges[index]?.id && quote === other.ranges[index]?.quote,
      )
    );
  }

  override toDOM(view: EditorView): HTMLElement {
    const group = view.dom.ownerDocument.createElement("div");
    for (const { id, quote } of this.ranges) {
      const button = view.dom.ownerDocument.createElement("button");
      button.type = "button";
      button.className = "cm-comment-marker";
      button.textContent = "●";
      button.setAttribute(
        "aria-label",
        `Open comment thread · ${visibleControls(quote.slice(0, 100))}`,
      );
      button.onclick = () => this.open(id, button);
      group.append(button);
    }
    return group;
  }
}

function rangesOnLine(view: EditorView, from: number, to: number) {
  const ranges = new Map<string, EditorCommentRange>();
  view.state.field(commentMarks).between(from, to, (start, end, mark) => {
    if (start >= from && start <= to) {
      const { id, quote } = mark.spec;
      ranges.set(id, { id, quote, from: start, to: end });
    }
  });
  return [...ranges.values()];
}

const commentTheme = EditorView.baseTheme({
  ".cm-comment-passage": {
    textDecoration: "underline 2px var(--color-muted-foreground)",
    cursor: "pointer",
  },
  ".cm-comment-marker": {
    padding: "0 0.25rem",
    color: "var(--color-muted-foreground)",
    cursor: "pointer",
  },
  ".cm-comment-marker:focus-visible": { outline: "2px solid var(--ring)" },
});

function marksExtension(open: OpenThread) {
  return [
    commentMarks,
    commentTheme,
    gutter({
      class: "cm-comment-gutter",
      side: "after",
      lineMarker(view, line) {
        const ranges = rangesOnLine(view, line.from, line.to);
        return ranges.length ? new CommentMarker(ranges, open) : null;
      },
      lineMarkerChange: ({ startState, state }) =>
        startState.field(commentMarks, false) !== state.field(commentMarks),
    }),
    EditorView.domEventHandlers({
      click(event, view) {
        if (
          event.detail !== 1 ||
          event.metaKey ||
          event.ctrlKey ||
          event.shiftKey ||
          event.altKey ||
          !view.state.selection.main.empty ||
          !(event.target instanceof Element)
        )
          return false;
        if (event.target.closest("a, button")) return false;
        const mark = event.target.closest<HTMLElement>(`[${threadAttribute}]`);
        const id = mark?.getAttribute(threadAttribute);
        if (mark && id) open(id, mark);
        return false;
      },
    }),
  ];
}

/** Installed only in live source editors. The other editors have no comment margin. */
export function commentSource(path: string) {
  return [EditorView.editorAttributes.of({ [editorAttribute]: path }), comments.of([])];
}

function currentPassage(view: EditorView, id: string) {
  let text: string | undefined;
  view.state.field(commentMarks).between(0, view.state.doc.length, (from, to, mark) => {
    if (mark.spec.id !== id) return;
    text = view.state.doc.sliceString(from, to);
    return false;
  });
  return text;
}

export function watchCommentEditor(root: HTMLElement, path: string, open: OpenThread) {
  let view: EditorView | null = null;
  let ranges: readonly EditorCommentRange[] = [];
  const attach = () => {
    if (view && root.contains(view.dom)) return;
    const element = root.querySelector<HTMLElement>(`[${editorAttribute}]`);
    const next =
      element?.getAttribute(editorAttribute) === path ? EditorView.findFromDOM(element) : null;
    if (next === view) return;
    if (view?.dom.isConnected) view.dispatch({ effects: comments.reconfigure([]) });
    view = next;
    if (view) {
      view.dispatch({ effects: comments.reconfigure(marksExtension(open)) });
      // CodeMirror hides passive gutters. This gutter contains native comment buttons.
      view.scrollDOM.querySelector(".cm-gutters-after")?.removeAttribute("aria-hidden");
      view.dispatch({ effects: setCommentMarks.of(ranges) });
    }
  };
  const observer = new MutationObserver(attach);
  observer.observe(root, { childList: true, subtree: true });
  attach();
  return {
    setRanges(next: readonly EditorCommentRange[]) {
      ranges = next;
      if (view && root.contains(view.dom)) view.dispatch({ effects: setCommentMarks.of(ranges) });
    },
    readPassage: (id: string) => (view ? currentPassage(view, id) : undefined),
    close() {
      observer.disconnect();
      if (view?.dom.isConnected) view.dispatch({ effects: comments.reconfigure([]) });
      view = null;
    },
  };
}
