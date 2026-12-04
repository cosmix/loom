import { Prec, type Extension } from "@codemirror/state";
import { EditorView, keymap, ViewPlugin } from "@codemirror/view";
import { yCollab, yUndoManagerKeymap } from "y-codemirror.next";
import { UndoManager } from "yjs";

import { ORIGIN_LOCAL, type LiveDocHandle } from "./provider";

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

export function liveBinding(handle: LiveDocHandle): Extension {
  const undoManager = new UndoManager(handle.ytext, { trackedOrigins: new Set([ORIGIN_LOCAL]) });
  return [
    yCollab(handle.ytext, handle.awareness, { undoManager }),
    keymap.of(yUndoManagerKeymap),
    readOnlyUndoGuard,
    ViewPlugin.define(() => ({ destroy: () => undoManager.destroy() })),
  ];
}
