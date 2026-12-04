import { historyField, historyKeymap } from "@codemirror/commands";
import { EditorView, keymap, runScopeHandlers } from "@codemirror/view";
import { atom } from "jotai/vanilla";
import { afterEach, expect, it } from "vitest";
import { yUndoManagerKeymap } from "y-codemirror.next";
import { Awareness } from "y-protocols/awareness";
import * as Y from "yjs";

import { createSourceEditor } from "@/plan/editor/codemirror";

import { ORIGIN_LOCAL, type LiveDocHandle } from "./provider";

const relayOrigin = Symbol("relay");
const cleanups: (() => void)[] = [];

afterEach(() => {
  while (cleanups.length > 0) cleanups.pop()?.();
});

function documentWithText(text: string): Y.Doc {
  const doc = new Y.Doc();
  doc.getText("text").insert(0, text);
  cleanups.push(() => doc.destroy());
  return doc;
}

function connectToRelay(server: Y.Doc): LiveDocHandle {
  const ydoc = documentWithText("");
  const awareness = new Awareness(ydoc);
  Y.applyUpdate(ydoc, Y.encodeStateAsUpdate(server), relayOrigin);
  const receive = (update: Uint8Array, origin: unknown) => {
    if (origin !== ydoc) Y.applyUpdate(ydoc, update, relayOrigin);
  };
  server.on("update", receive);
  ydoc.on("update", (update: Uint8Array, origin: unknown) => {
    if (origin !== relayOrigin) Y.applyUpdate(server, update, ydoc);
  });
  cleanups.push(() => server.off("update", receive));
  return {
    path: "product/f/a.md",
    ydoc,
    ytext: ydoc.getText("text"),
    awareness,
    incarnation: "test",
    editable: true,
    synced: Promise.resolve(),
    status: atom("saved" as const),
    onAck: () => () => {},
    onReplaced: () => () => {},
    close: () => ydoc.destroy(),
  };
}

function mount(live?: LiveDocHandle) {
  const parent = document.createElement("div");
  document.body.append(parent);
  const editor = createSourceEditor(parent, { doc: live ? "" : "solo", live, mode: "source" });
  cleanups.push(() => {
    editor.destroy();
    parent.remove();
  });
  const dom = parent.querySelector<HTMLElement>(".cm-editor");
  const view = dom && EditorView.findFromDOM(dom);
  if (!view) throw new Error("Missing CodeMirror editor");
  return { editor, view };
}

function undo(view: EditorView): void {
  const run = yUndoManagerKeymap.find(({ key }) => key === "Mod-z")?.run;
  if (!run) throw new Error("Missing Yjs undo binding");
  run(view);
}

it("test_keep_codemirror_history_only_in_solo_mode", () => {
  const solo = mount().view;
  const live = mount(connectToRelay(documentWithText("live"))).view;
  expect(solo.state.field(historyField, false)).toBeDefined();
  expect(live.state.field(historyField, false)).toBeUndefined();
  const bindings = live.state.facet(keymap).flat();
  for (const binding of historyKeymap) expect(bindings).not.toContain(binding);
  for (const binding of yUndoManagerKeymap) expect(bindings).toContain(binding);
});

it("test_undo_preserves_remote_edits", () => {
  const server = documentWithText("");
  const first = mount(connectToRelay(server)).view;
  const second = mount(connectToRelay(server)).view;
  first.dispatch({ changes: { from: 0, insert: "mine" } });
  second.dispatch({ changes: { from: 4, insert: "theirs" } });
  expect(first.state.sliceDoc()).toBe("minetheirs");

  undo(first);
  undo(first);
  expect(first.state.sliceDoc()).toBe("theirs");
  expect(second.state.sliceDoc()).toBe("theirs");
  expect(server.getText("text").toString()).toBe("theirs");
});

it("test_undo_tracks_explicit_local_transactions", () => {
  const server = documentWithText("text");
  const live = connectToRelay(server);
  const { view } = mount(live);
  live.ydoc.transact(() => live.ytext.insert(0, "my "), ORIGIN_LOCAL);
  expect(view.state.sliceDoc()).toBe("my text");

  undo(view);
  expect(view.state.sliceDoc()).toBe("text");
  expect(server.getText("text").toString()).toBe("text");
});

it("test_block_undo_shortcut_while_read_only", () => {
  const server = documentWithText("text");
  const { editor, view } = mount(connectToRelay(server));
  view.dispatch({ changes: { from: 0, insert: "my " } });
  editor.setReadOnly(true);

  const mac = navigator.platform.includes("Mac");
  const event = new KeyboardEvent("keydown", { key: "z", ctrlKey: !mac, metaKey: mac });
  expect(runScopeHandlers(view, event, "editor")).toBe(true);
  expect(view.state.sliceDoc()).toBe("my text");
  expect(server.getText("text").toString()).toBe("my text");
});

it("test_relay_second_line_edit_after_crlf_and_emoji", () => {
  const file = "first\r\nA🙂B\r\nlast\r\n";
  const server = documentWithText(file.replace(/\r\n?/g, "\n"));
  const first = mount(connectToRelay(server)).view;
  const second = mount(connectToRelay(server)).view;
  const from = first.state.doc.line(2).from + "A🙂".length;
  first.dispatch({ changes: { from, insert: "!" } });

  const expected = "first\nA🙂!B\nlast\n";
  expect(first.state.sliceDoc()).toBe(expected);
  expect(second.state.sliceDoc()).toBe(expected);
  expect(server.getText("text").toString()).toBe(expected);
});

it("test_rebind_resets_undo_and_switches_documents", () => {
  const old = connectToRelay(documentWithText("old"));
  const { editor, view } = mount(old);
  view.dispatch({ changes: { from: 3, insert: " edit" } });

  const server = documentWithText("replacement");
  const next = connectToRelay(server);
  editor.rebindLive(null);
  expect(view.state.readOnly).toBe(true);
  editor.rebindLive(next);
  expect(view.state.readOnly).toBe(false);
  old.ytext.insert(0, "stale ");
  undo(view);
  expect(view.state.sliceDoc()).toBe("replacement");
  expect(old.ytext.toString()).toBe("stale old edit");

  server.getText("text").insert(0, "a ");
  expect(view.state.sliceDoc()).toBe("a replacement");
  view.dispatch({ changes: { from: 0, insert: "now " } });
  expect(server.getText("text").toString()).toBe("now a replacement");
  undo(view);
  expect(view.state.sliceDoc()).toBe("a replacement");
});
