import { Compartment, EditorState, Prec, type Extension, type Range } from "@codemirror/state";
import {
  Decoration,
  EditorView,
  keymap,
  ViewPlugin,
  WidgetType,
  type ViewUpdate,
} from "@codemirror/view";
import { yCollab, yRemoteSelectionsTheme, yUndoManagerKeymap } from "y-codemirror.next";
import { UndoManager } from "yjs";

import { ISOLATED_LTR, visibleControls } from "@/plan/chat/visible-controls";
import type { Colour } from "@/plan/api/schema-live-presence";
import { featureOfDocPath } from "@/plan/feature/source-href";
import type { Store } from "@/state/store";

import { observeCursors, publishSelection, type RemoteCursor } from "./cursor-awareness";
import { CLAUDE_COLOUR, hueColour, hueInk, hueTint } from "./hue";
import { resolveRange } from "./notices";
import { followTargetAtom, personInk, presenceByFeatureAtom } from "./presence-atoms";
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

const passageTheme = EditorView.baseTheme({
  ".cm-live-passage": {
    textDecoration: "underline dotted",
    textUnderlineOffset: "0.2em",
  },
  ".cm-live-flash": {
    backgroundColor: `color-mix(in oklch, ${CLAUDE_COLOUR} 28%, transparent)`,
    animation: "cm-live-flash-fade 3s ease-out",
  },
  "@keyframes cm-live-flash-fade": {
    from: { backgroundColor: `color-mix(in oklch, ${CLAUDE_COLOUR} 55%, transparent)` },
    to: { backgroundColor: `color-mix(in oklch, ${CLAUDE_COLOUR} 28%, transparent)` },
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
    // The local cursor extension owns awareness publication and rendering.
    yCollab(handle.ytext, null, { undoManager }),
    liveCursors(handle),
    keymap.of(yUndoManagerKeymap),
    readOnlyUndoGuard,
    livePassages(handle),
    ViewPlugin.define(() => ({ destroy: () => undoManager.destroy() })),
  ];
}

const cursorTheme = [
  yRemoteSelectionsTheme,
  EditorView.theme({
    ".cm-ySelectionCaret": {
      pointerEvents: "none",
      userSelect: "none",
    },
    ".cm-ySelectionCaret[data-away]": { opacity: "0.45" },
    // The name stays for as long as the caret shows, on a chip filled with the person's colour.
    ".cm-ySelectionCaret > .cm-ySelectionInfo": {
      ...ISOLATED_LTR,
      color: "var(--live-caret-ink)",
      backgroundColor: "var(--live-caret)",
      border: "none",
      borderRadius: "var(--corner-control)",
      padding: "1px 4px",
      opacity: "1",
    },
    ".cm-ySelection, .cm-yLineSelection": { backgroundColor: "var(--live-selection)" },
    ".cm-ySelection[data-away], .cm-yLineSelection[data-away]": {
      backgroundColor: "color-mix(in oklch, var(--live-selection) 45%, transparent)",
    },
  }),
];

class RemoteCaret extends WidgetType {
  readonly cursor: RemoteCursor;
  readonly ink: string;
  readonly away: boolean;

  constructor(cursor: RemoteCursor, ink: string, away: boolean) {
    super();
    this.cursor = cursor;
    this.ink = ink;
    this.away = away;
  }

  eq(other: RemoteCaret): boolean {
    return (
      this.cursor.client === other.cursor.client &&
      this.cursor.user.name === other.cursor.user.name &&
      this.cursor.user.color === other.cursor.user.color &&
      this.ink === other.ink &&
      this.away === other.away
    );
  }

  toDOM(view: EditorView): HTMLElement {
    const doc = view.dom.ownerDocument;
    const caret = doc.createElement("span");
    caret.className = "cm-ySelectionCaret";
    caret.setAttribute("aria-hidden", "true");
    caret.style.borderColor = "var(--live-caret)";
    const flag = doc.createElement("span");
    flag.className = "cm-ySelectionInfo";
    caret.append("\u2060", flag);
    this.updateDOM(caret);
    return caret;
  }

  updateDOM(caret: HTMLElement): boolean {
    caret.toggleAttribute("data-away", this.away);
    caret.style.setProperty("--live-caret", this.cursor.user.color);
    caret.style.setProperty("--live-caret-ink", this.ink);
    caret.querySelector(".cm-ySelectionInfo")!.textContent = visibleControls(this.cursor.user.name);
    return true;
  }
}

function drawnCaret(view: EditorView, head: number, side = 1) {
  // A nonempty point decoration is a replacement, including the preview's hidden markers.
  // Place the widget outside the replacement so it survives inclusive decorations as well.
  let from = head;
  let to = head;
  for (const source of view.state.facet(EditorView.decorations)) {
    const decorations = typeof source === "function" ? source(view) : source;
    decorations?.between(head, head, (start, end, value) => {
      if (!value.point || start === end) return;
      from = Math.min(from, start);
      to = Math.max(to, end);
    });
  }
  if (from === to) return { pos: head, side };
  return head - from < to - head ? { pos: from, side: -1 } : { pos: to, side: 1 };
}

function cursorDecorations(
  view: EditorView,
  cursor: RemoteCursor,
  ink: string,
  away: boolean,
): Range<Decoration>[] {
  const { anchor, head, user } = cursor;
  const { pos, side } = drawnCaret(view, head, head > anchor ? -1 : 1);
  const caret = Decoration.widget({ side, widget: new RemoteCaret(cursor, ink, away) }).range(pos);
  if (anchor === head) return [caret];
  // The tint is purely visual. Keep the underlying document text in the accessibility tree.
  const mark = Decoration.mark({
    class: "cm-ySelection",
    attributes: {
      style: `--live-selection: ${user.colorLight}`,
      ...(away ? { "data-away": "" } : {}),
    },
  }).range(Math.min(anchor, head), Math.max(anchor, head));
  return [caret, mark];
}

const followLock = Prec.highest([EditorState.readOnly.of(true), EditorView.editable.of(false)]);

const cursorViews = new WeakMap<EditorView, CursorView>();

function withColour(cursor: RemoteCursor, colour: Colour): RemoteCursor {
  const user = { ...cursor.user, colour, color: hueColour(colour), colorLight: hueTint(colour) };
  return { ...cursor, user };
}

class CursorView {
  decorations = Decoration.none;
  private readonly view: EditorView;
  private readonly handle: LiveDocHandle;
  private readonly lock: Compartment;
  private readonly store: Store | undefined;
  private readonly feature: string | null;
  private readonly observer;
  private readonly unsubscribe: (() => void)[];
  private queued = false;
  private active = true;
  private centred: { client: number; pos: number } | undefined;

  constructor(view: EditorView, handle: LiveDocHandle, lock: Compartment) {
    this.view = view;
    this.handle = handle;
    this.lock = lock;
    const store = handle.store;
    this.store = store;
    this.feature = featureOfDocPath(handle.path);
    this.observer = observeCursors(handle, this.schedule);
    this.unsubscribe = store
      ? [
          store.sub(presenceByFeatureAtom, this.schedule),
          store.sub(followTargetAtom, this.schedule),
        ]
      : [];
    cursorViews.set(view, this);
    this.schedule();
  }

  // Awareness and Y.Text can notify during a CodeMirror update.
  private schedule = () => {
    if (this.queued) return;
    this.queued = true;
    queueMicrotask(() => {
      this.queued = false;
      if (this.active) this.dispatch();
    });
  };

  followedCursor() {
    const target = this.store?.get(followTargetAtom);
    if (!target) return undefined;
    const length = this.view.state.doc.length;
    return this.observer
      .read()
      .filter(({ user, anchor, head }) => user.id === target && anchor <= length && head <= length)
      .sort((a, b) => b.activeAt - a.activeAt)[0];
  }

  private dispatch() {
    const target = this.store?.get(followTargetAtom);
    const config = target ? followLock : [];
    const current = this.lock.get(this.view.state);
    const effects = (current === followLock) === !!target ? [] : [this.lock.reconfigure(config)];
    const cursor = this.followedCursor();
    if (cursor) {
      const { pos } = drawnCaret(this.view, cursor.head);
      if (this.centred?.client !== cursor.client || this.centred.pos !== pos) {
        this.centred = { client: cursor.client, pos };
        effects.push(EditorView.scrollIntoView(pos, { y: "center" }));
      }
    } else {
      this.centred = undefined;
    }
    this.view.dispatch({ effects });
  }

  /** The ink for the caret's name chip: the pair of the colour the server gave the caret. */
  private inkOf({ user }: RemoteCursor): string {
    return user.colour === undefined
      ? personInk(this.feature ?? "", user.id, user.name)
      : hueInk(user.colour);
  }

  private refresh() {
    const length = this.view.state.doc.length;
    const entries =
      (this.feature && this.store?.get(presenceByFeatureAtom).get(this.feature)) || [];
    const away = new Set(entries.filter((entry) => entry.away).map((entry) => entry.person));
    const ranges = this.observer.read().flatMap((read) => {
      if (read.anchor > length || read.head > length) return [];
      // The colour in the awareness state is the one stamped when the caret was announced; the
      // person's colour now, after a rename, is the one in presence.
      const colour = entries.find((entry) => entry.person === read.user.id)?.colour;
      const cursor = colour === undefined ? read : withColour(read, colour);
      return cursorDecorations(this.view, cursor, this.inkOf(cursor), away.has(cursor.user.id));
    });
    this.decorations = Decoration.set(ranges, true);
  }

  update(update: ViewUpdate) {
    if (update.focusChanged || update.selectionSet || update.docChanged) {
      if (this.view.hasFocus) publishSelection(this.handle, update.state.selection.main);
      else if (update.focusChanged) publishSelection(this.handle, null);
    }
    this.refresh();
  }

  destroy() {
    cursorViews.delete(this.view);
    this.active = false;
    this.observer.close();
    for (const stop of this.unsubscribe) stop();
    publishSelection(this.handle, null);
  }
}

/** An available remote caret takes precedence over the followed viewport anchor. */
export function hasFollowCursor(view: EditorView): boolean {
  return cursorViews.get(view)?.followedCursor() !== undefined;
}

/** Draw the Yjs awareness protocol's carets and selections in the live editor. */
function liveCursors(handle: LiveDocHandle): Extension {
  const lock = new Compartment();
  return [
    cursorTheme,
    lock.of(handle.store?.get(followTargetAtom) ? followLock : []),
    ViewPlugin.define((view) => new CursorView(view, handle, lock), {
      decorations: (plugin) => plugin.decorations,
    }),
  ];
}
