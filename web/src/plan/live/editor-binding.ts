import { Prec, type Extension } from "@codemirror/state";
import { Decoration, EditorView, keymap, ViewPlugin } from "@codemirror/view";
import { yCollab, yUndoManagerKeymap } from "y-codemirror.next";
import { UndoManager } from "yjs";

import { ORIGIN_LOCAL, type LiveDocHandle } from "./provider";
import { resolveRange } from "./notices";

// yCollab's undo commands call Yjs directly, bypassing CodeMirror's read-only checks.
const readOnlyUndoGuard = Prec.high([
  keymap.of(
    yUndoManagerKeymap.map((binding) => ({
      ...binding,
      run: (view) => view.state.readOnly,
      preventDefault: false,
    })),
  ),
  EditorView.domEventHandlers({
    beforeinput(event, view) {
      return (
        view.state.readOnly &&
        (event.inputType === "historyUndo" || event.inputType === "historyRedo")
      );
    },
  }),
]);

const passageTheme = EditorView.baseTheme({
  ".cm-live-passage": {
    textDecoration: "underline dotted",
    textUnderlineOffset: "0.2em",
  },
  ".cm-live-flash": {
    backgroundColor: "color-mix(in oklch, var(--series-6) 28%, transparent)",
    animation: "cm-live-flash-fade 3s ease-out",
  },
  "@keyframes cm-live-flash-fade": {
    from: { backgroundColor: "color-mix(in oklch, var(--series-6) 55%, transparent)" },
    to: { backgroundColor: "color-mix(in oklch, var(--series-6) 28%, transparent)" },
  },
  "@media (prefers-reduced-motion: reduce)": {
    ".cm-live-flash": { animation: "none" },
  },
});

function passageDecorations(view: EditorView, handle: LiveDocHandle) {
  const doc = view.state.doc;
  const ranges = handle.writing?.ranges().flatMap(({ anchor, flash }) => {
    const range = resolveRange(handle.ydoc, anchor);
    if (!range || range.end > doc.length) return [];
    const className = flash ? "cm-live-flash" : "cm-live-passage";
    return range.start === range.end
      ? [Decoration.line({ class: className }).range(doc.lineAt(range.start).from)]
      : [Decoration.mark({ class: className }).range(range.start, range.end)];
  });
  return Decoration.set(ranges ?? [], true);
}

function livePassages(handle: LiveDocHandle): Extension {
  return [
    passageTheme,
    ViewPlugin.define(
      (view) => {
        let active = true;
        let scheduled = false;
        const unsubscribe = handle.writing?.onRanges(() => {
          if (scheduled) return;
          scheduled = true;
          // Yjs may notify while this view is already applying an edit.
          queueMicrotask(() => {
            scheduled = false;
            if (active) view.dispatch({});
          });
        });
        return {
          decorations: passageDecorations(view, handle),
          update() {
            this.decorations = passageDecorations(view, handle);
          },
          destroy() {
            active = false;
            unsubscribe?.();
          },
        };
      },
      { decorations: (plugin) => plugin.decorations },
    ),
  ];
}

export function liveBinding(handle: LiveDocHandle): Extension {
  const undoManager = new UndoManager(handle.ytext, { trackedOrigins: new Set([ORIGIN_LOCAL]) });
  return [
    yCollab(handle.ytext, handle.awareness, { undoManager }),
    keymap.of(yUndoManagerKeymap),
    readOnlyUndoGuard,
    livePassages(handle),
    ViewPlugin.define(() => ({ destroy: () => undoManager.destroy() })),
  ];
}
