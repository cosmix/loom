// The lazy CodeMirror chunk: this module and the modules it imports (live-preview, md-commands,
// marks-gutter, view-handle) are the only ones that statically import @codemirror/* or @lezer/*.
// Every other file reaches them through loadCodeMirror() in ./load.
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { markdown, markdownLanguage } from "@codemirror/lang-markdown";
import { yaml } from "@codemirror/lang-yaml";
import { HighlightStyle, LanguageDescription, syntaxHighlighting } from "@codemirror/language";
import { MergeView, unifiedMergeView } from "@codemirror/merge";
import { search, searchKeymap } from "@codemirror/search";
import { Compartment, EditorState, type Extension } from "@codemirror/state";
import { EditorView, keymap, lineNumbers } from "@codemirror/view";
import { tags } from "@lezer/highlight";

import { liveBinding } from "@/plan/live/editor-binding";
import type { LiveDocHandle } from "@/plan/live/provider";

import { detectLineBreak, withLineBreak } from "./line-break";
import { livePreview, type EditorMode } from "./live-preview";
import { commentSource, marksField, marksGutter, setMarks } from "./marks-gutter";
import { formatCommand, formatKeymap, saveKeymap, type FormatCommand } from "./md-commands";
import { themeSpec } from "./theme";
import { viewHandle } from "./view-handle";

export type { EditorMode, FormatCommand };
export { watchCommentEditor } from "./marks-gutter";
export { applyEditorAnchor, readEditorAnchor } from "./view-handle";

type Change = (text: string) => void;

/**
 * 1-based inclusive document lines. `side` is set only by a side-by-side diff handle: the
 * lines are in the text before or after the change.
 */
export type LineSpan = { start: number; end: number; side?: "before" | "after" };

export interface EditorHandle {
  destroy(): void;
  getText(): string;
  setText(text: string): void;
  searchOpen(): boolean;
  /** Moves the cursor to the start of a 1-based line (clamped) and scrolls it to the centre. */
  scrollToLine(line: number): void;
  /** Scrolls a diff's first changed chunk to the centre; does nothing where nothing changed. */
  scrollToFirstChange(): void;
  /**
   * The 1-based inclusive document lines a DOM range covers, or null when the range is not
   * inside an editor this handle owns (for a merge view, only the editable right side).
   */
  rangeLines(range: Range): LineSpan | null;
  /** The document text between a DOM range's mapped positions, or null outside this editor. */
  rangeText(range: Range): string | null;
}

export interface MergeHandle extends EditorHandle {
  /** Makes the editable (right) side read-only or editable again; revert controls follow. */
  setReadOnly(readOnly: boolean): void;
}

export interface SourceEditorHandle extends EditorHandle {
  /** Marks 1-based lines in the gutter; lines outside the document are ignored. */
  setGutterMarks(lines: readonly number[]): void;
  mode(): EditorMode;
  /** Reconfigures one compartment; text, selection and history are kept. */
  setMode(mode: EditorMode): void;
  setReadOnly(readOnly: boolean): void;
  /** Locks and detaches on null. A replacement handle must have synced before it is attached. */
  rebindLive(live: LiveDocHandle | null): void;
  /** Applies a toolbar command to the selection as one undoable transaction; no-op read-only. */
  format(command: FormatCommand): void;
}

export interface SourceEditorOptions {
  doc: string;
  live?: LiveDocHandle;
  readOnly?: boolean;
  onChange?: Change;
  onSave?: () => void;
  /** Defaults to "preview". */
  mode?: EditorMode;
  /** Mod-click on a link in live preview; the raw href from the Markdown source. */
  onFollowLink?(href: string): void;
}

export interface MergeViewOptions {
  left: string;
  right: string;
  onChange?: Change;
  /** Mod-s on the editable side; the browser's save dialog never opens. */
  onSave?: () => void;
  /** Starts the editable side read-only; `setReadOnly` changes it later. */
  readOnly?: boolean;
}

export interface DiffViewOptions {
  before: string;
  after: string;
  unified?: boolean;
}

/** Width below which a diff falls back to the unified layout. */
export const UNIFIED_BELOW_PX = 900;

const yamlDescription = LanguageDescription.of({
  name: "yaml",
  alias: ["yml"],
  support: yaml(),
});

/** Resolves a Markdown fence info string to a language; `yaml` and `yml` map to lang-yaml. */
export function codeLanguages(info: string): LanguageDescription | null {
  const tag = info.trim().toLowerCase();
  return yamlDescription.alias.includes(tag) || tag === yamlDescription.name
    ? yamlDescription
    : null;
}

const theme = EditorView.theme(themeSpec);

// CodeMirror picks its light or dark base rules (selection, search panel, merge colours) from
// a facet, not from CSS, so the facet follows the page's `.dark` class through a compartment.
const colourScheme = new Compartment();
const pageIsDark = (): boolean => document.documentElement.classList.contains("dark");
const schemeExtension = (dark: boolean): Extension => EditorView.darkTheme.of(dark);

/** Keeps `views` on the page's colour scheme; returns the stop function. */
function followColourScheme(views: readonly EditorView[]): () => void {
  let dark = pageIsDark();
  const observer = new MutationObserver(() => {
    if (pageIsDark() === dark) return;
    dark = pageIsDark();
    for (const view of views) {
      view.dispatch({ effects: colourScheme.reconfigure(schemeExtension(dark)) });
    }
  });
  observer.observe(document.documentElement, { attributes: true, attributeFilter: ["class"] });
  return () => observer.disconnect();
}

/** The destroy function for views that follow the colour scheme. */
function destroyWith(views: readonly EditorView[], destroy: () => void): () => void {
  const stop = followColourScheme(views);
  return () => {
    stop();
    destroy();
  };
}

// Colours are design-token variables only, so both colour schemes follow the page.
const highlightStyle = HighlightStyle.define([
  { tag: tags.heading, fontWeight: "bold", color: "var(--foreground)" },
  { tag: tags.strong, fontWeight: "bold" },
  { tag: tags.emphasis, fontStyle: "italic" },
  { tag: tags.strikethrough, textDecoration: "line-through" },
  { tag: tags.link, color: "var(--chart-1)", textDecoration: "underline" },
  { tag: tags.url, color: "var(--chart-1)" },
  { tag: tags.monospace, color: "var(--chart-2)" },
  { tag: [tags.string, tags.special(tags.string)], color: "var(--chart-2)" },
  { tag: [tags.number, tags.integer, tags.float], color: "var(--chart-4)" },
  { tag: [tags.atom, tags.bool, tags.null], color: "var(--chart-4)" },
  { tag: [tags.keyword, tags.operatorKeyword], color: "var(--chart-3)" },
  { tag: [tags.propertyName, tags.definition(tags.propertyName)], color: "var(--chart-1)" },
  { tag: [tags.comment, tags.quote], color: "var(--muted-foreground)", fontStyle: "italic" },
  {
    tag: [tags.meta, tags.processingInstruction, tags.punctuation, tags.contentSeparator],
    color: "var(--muted-foreground)",
  },
]);

// Tab and Shift-Tab are left to the browser so keyboard users can leave the editor (WCAG
// 2.1.2); Mod-] and Mod-[ in the default keymap still indent. `label` names the textbox.
const baseExtensions = (label: string, withHistory = true): Extension[] => [
  ...(withHistory ? [history()] : []),
  search({ top: true }),
  syntaxHighlighting(highlightStyle),
  markdown({ base: markdownLanguage, codeLanguages }),
  EditorView.lineWrapping,
  EditorView.contentAttributes.of({ "aria-label": label }),
  keymap.of([...defaultKeymap, ...(withHistory ? historyKeymap : []), ...searchKeymap]),
  theme,
  colourScheme.of(schemeExtension(pageIsDark())),
];

// Merge and diff views always show source; the source editor keeps line numbers in its mode.
const withLineNumbers = (label: string): Extension[] => [lineNumbers(), ...baseExtensions(label)];

// sliceDoc joins lines with the configured separator, so a CRLF file reads back as CRLF.
function changeListener(onChange: Change | undefined): Extension {
  return EditorView.updateListener.of((update) => {
    if (update.docChanged) onChange?.(update.state.sliceDoc());
  });
}

function readOnlyExtensions(readOnly: boolean): Extension[] {
  return readOnly ? [EditorState.readOnly.of(true), EditorView.editable.of(false)] : [];
}

// The merge view's editable side switches read-only without being rebuilt, which would drop
// the user's edits.
const editableSide = new Compartment();

// Switching modes is one reconfigure: text, selection and history are never rebuilt.
const modeCompartment = new Compartment();
const liveCompartment = new Compartment();

function rebindSource(view: EditorView, live: LiveDocHandle | null, readOnly: boolean): void {
  const text = live?.ytext.toString();
  // yCollab reuses plugin identities. Remove the old plugins before attaching the new ones,
  // and replace the text while neither binding can publish the replacement as an edit.
  view.dispatch({
    effects: [liveCompartment.reconfigure([]), editableSide.reconfigure(readOnlyExtensions(true))],
    changes:
      text === undefined || text === view.state.sliceDoc()
        ? undefined
        : { from: 0, to: view.state.doc.length, insert: text },
  });
  if (live) {
    view.dispatch({
      effects: [
        liveCompartment.reconfigure(liveBinding(live)),
        editableSide.reconfigure(readOnlyExtensions(readOnly)),
      ],
    });
  }
}

function modeExtension(
  mode: EditorMode,
  onFollowLink: SourceEditorOptions["onFollowLink"],
): Extension {
  if (mode === "source") return lineNumbers();
  return [
    livePreview({ onFollowLink }),
    EditorView.editorAttributes.of({ class: "cm-live-preview" }),
  ];
}

// Pasted and dropped text is split only on the configured separator, so LF text would stay
// inside one line of a CRLF document unless its breaks are rewritten first.
const lineBreakExtensions = (separator: string): Extension[] => [
  EditorState.lineSeparator.of(separator),
  EditorView.clipboardInputFilter.of((text, state) => withLineBreak(text, state.lineBreak)),
];

function sourceState(options: SourceEditorOptions, mode: EditorMode): EditorState {
  // A CRLF or CR file keeps its breaks: CodeMirror otherwise splits on every kind and joins
  // with LF, which would rewrite each line on an untouched save.
  const { live, onSave, onFollowLink } = options;
  const separator = live ? null : detectLineBreak(options.doc);
  return EditorState.create({
    doc: live ? live.ytext.toString() : options.doc,
    extensions: [
      ...(separator === null ? [] : lineBreakExtensions(separator)),
      saveKeymap(() => onSave?.()),
      formatKeymap(),
      ...baseExtensions("Document source", !live),
      modeCompartment.of(modeExtension(mode, onFollowLink)),
      liveCompartment.of(live ? liveBinding(live) : []),
      ...(live ? commentSource(live.path) : []),
      marksField,
      marksGutter,
      editableSide.of(readOnlyExtensions(options.readOnly === true || live?.editable === false)),
      changeListener(options.onChange),
    ],
  });
}

export function createSourceEditor(
  parent: HTMLElement,
  options: SourceEditorOptions,
): SourceEditorHandle {
  let mode = options.mode ?? "preview";
  let live = options.live ?? null;
  let readOnly = options.readOnly ?? false;
  const isLive = live !== null;
  const locked = () => readOnly || (isLive && !live?.editable);
  const view = new EditorView({ parent, state: sourceState(options, mode) });
  return {
    ...viewHandle(
      view,
      destroyWith([view], () => view.destroy()),
    ),
    setGutterMarks: (lines) => view.dispatch({ effects: setMarks.of(lines) }),
    setReadOnly: (next) => {
      readOnly = next;
      view.dispatch({ effects: editableSide.reconfigure(readOnlyExtensions(locked())) });
    },
    rebindLive: (next) => {
      if (!isLive) return;
      live = next;
      rebindSource(view, live, locked());
    },
    mode: () => mode,
    setMode(next) {
      mode = next;
      view.dispatch({
        effects: modeCompartment.reconfigure(modeExtension(next, options.onFollowLink)),
      });
    },
    format(command) {
      if (formatCommand(command)(view)) view.focus();
    },
  };
}

export function createMergeView(parent: HTMLElement, options: MergeViewOptions): MergeHandle {
  const readOnly = options.readOnly ?? false;
  const merge = new MergeView({
    parent,
    a: {
      doc: options.left,
      extensions: [...withLineNumbers("Version on disk"), ...readOnlyExtensions(true)],
    },
    b: {
      doc: options.right,
      extensions: [
        ...(options.onSave ? [saveKeymap(options.onSave)] : []),
        ...withLineNumbers("Your version"),
        editableSide.of(readOnlyExtensions(readOnly)),
        changeListener(options.onChange),
      ],
    },
    revertControls: readOnly ? undefined : "a-to-b",
    highlightChanges: true,
    gutter: true,
  });
  const handle = viewHandle(
    merge.b,
    destroyWith([merge.a, merge.b], () => merge.destroy()),
  );
  return {
    ...handle,
    setReadOnly(locked) {
      merge.b.dispatch({ effects: editableSide.reconfigure(readOnlyExtensions(locked)) });
      // Reverting a chunk edits the right side directly, so the controls go with editing.
      merge.reconfigure({ revertControls: locked ? undefined : "a-to-b" });
    },
  };
}

export function createDiffView(parent: HTMLElement, options: DiffViewOptions): EditorHandle {
  const unified = options.unified ?? parent.clientWidth < UNIFIED_BELOW_PX;
  const readOnly = readOnlyExtensions(true);
  if (unified) {
    const view = new EditorView({
      parent,
      state: EditorState.create({
        doc: options.after,
        extensions: [
          ...withLineNumbers("Changes"),
          ...readOnly,
          unifiedMergeView({ original: options.before, mergeControls: false, gutter: true }),
        ],
      }),
    });
    return viewHandle(
      view,
      destroyWith([view], () => view.destroy()),
    );
  }
  const merge = new MergeView({
    parent,
    a: { doc: options.before, extensions: [...withLineNumbers("Before"), ...readOnly] },
    b: { doc: options.after, extensions: [...withLineNumbers("After"), ...readOnly] },
    highlightChanges: true,
    gutter: true,
  });
  const destroy = destroyWith([merge.a, merge.b], () => merge.destroy());
  return viewHandle(merge.b, destroy, [merge.a]);
}
