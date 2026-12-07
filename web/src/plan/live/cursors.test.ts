import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { atom, createStore } from "jotai/vanilla";
import { afterEach, expect, it, vi } from "vitest";
import { applyAwarenessUpdate, Awareness, encodeAwarenessUpdate } from "y-protocols/awareness";
import * as sync from "y-protocols/sync";
import * as Y from "yjs";

import { createSourceEditor } from "@/plan/editor/codemirror";

import { applyView, loadEditorLookup } from "./follow-scroll";
import { encodeFrame, FrameKind } from "./frames";
import { hueColour, hueInk } from "./hue";
import { followTargetAtom, presenceByFeatureAtom, showOthersPointersAtom } from "./presence-atoms";
import { hostedClient, serverDoc } from "./provider-test-client";
import type { LiveDocHandle } from "./provider";

const PATH = "product/alpha/index.md";
const USER = {
  id: "p-bo",
  name: "Bo Lee",
  color: "red",
  colorLight: "pink",
  colour: { hue: 207, l: 2 },
};
const cleanups: (() => void)[] = [];

afterEach(() => {
  while (cleanups.length) cleanups.pop()?.();
  vi.useRealTimers();
});

function fixture(readOnly = false, mode: "source" | "preview" = "source") {
  const store = createStore();
  const remoteDoc = new Y.Doc();
  const ydoc = new Y.Doc();
  const awareness = new Awareness(ydoc);
  const remote = new Awareness(remoteDoc);
  const text = "first\n## Heading";
  remoteDoc.getText("text").insert(0, text);
  Y.applyUpdate(ydoc, Y.encodeStateAsUpdate(remoteDoc));
  const live: LiveDocHandle & { store: typeof store } = {
    store,
    path: PATH,
    ydoc,
    awareness,
    ytext: ydoc.getText("text"),
    editable: true,
    synced: Promise.resolve(),
    status: atom("saved"),
    incarnation: "test",
    onAck: () => () => {},
    onReplaced: () => () => {},
    close: () => ydoc.destroy(),
  };
  const host = document.createElement("div");
  document.body.append(host);
  const editor = createSourceEditor(host, { doc: text, live, mode, readOnly });
  const view = EditorView.findFromDOM(host.querySelector<HTMLElement>(".cm-editor")!)!;
  cleanups.push(() => {
    editor.destroy();
    ydoc.destroy();
    remoteDoc.destroy();
    host.remove();
  });
  const move = (head: number, anchor = head) => {
    const ytext = remoteDoc.getText("text");
    remote.setLocalState({
      user: USER,
      cursor: {
        head: Y.createRelativePositionFromTypeIndex(ytext, head),
        anchor: Y.createRelativePositionFromTypeIndex(ytext, anchor),
      },
    });
    applyAwarenessUpdate(awareness, encodeAwarenessUpdate(remote, [remote.clientID]), null);
  };
  return { store, view, move, caret: () => host.querySelector<HTMLElement>(".cm-ySelectionCaret") };
}

it("test_cursor_flag_keeps_its_name_on_a_chip_in_the_person_colour", async () => {
  vi.useFakeTimers();
  const { caret, move, store, view } = fixture();
  store.set(showOthersPointersAtom, false);
  move(3, 1);
  await Promise.resolve();
  expect(caret()?.getAttribute("aria-hidden")).toBe("true");
  expect(caret()?.textContent).toContain(USER.name);
  expect(view.contentDOM.querySelector(".cm-ySelection")?.textContent).toBe("ir");
  await vi.advanceTimersByTimeAsync(60_000);
  const flag = caret()!.querySelector<HTMLElement>(".cm-ySelectionInfo")!;
  expect(flag.textContent).toBe(USER.name);
  expect(caret()?.hasAttribute("data-faded")).toBe(false);
  expect(caret()?.style.getPropertyValue("--live-caret")).toBe(USER.color);
  // The server's colour picks the ink that reads on the chip.
  expect(caret()?.style.getPropertyValue("--live-caret-ink")).toBe(hueInk(USER.colour));
  // The chip is filled with the caret's colour ("red") and never faded.
  const { backgroundColor, opacity } = getComputedStyle(flag);
  expect([backgroundColor, opacity]).toEqual(["rgb(255, 0, 0)", "1"]);
});

it("test_caret_takes_the_colour_presence_gives_the_person_now", async () => {
  const { caret, move, store } = fixture();
  move(3);
  await Promise.resolve();
  expect(caret()?.style.getPropertyValue("--live-caret")).toBe(USER.color);
  store.set(
    presenceByFeatureAtom,
    new Map([
      [
        "alpha",
        [
          {
            person: USER.id,
            name: "Bo Lee",
            role: "editor",
            slot: 1,
            sharing: false,
            claude: false,
            colour: { hue: 12, l: 0, c: 0 },
            away: false,
            location: { kind: "document", path: PATH, editing: true },
          },
        ],
      ],
    ]),
  );
  await Promise.resolve();
  expect(caret()?.style.getPropertyValue("--live-caret")).toBe(hueColour({ hue: 12, l: 0, c: 0 }));
  expect(caret()?.style.getPropertyValue("--live-caret-ink")).toBe(hueInk({ hue: 12, l: 0, c: 0 }));
});

it("test_presence_away_dims_an_existing_cursor", async () => {
  const { caret, move, store } = fixture();
  move(3);
  await Promise.resolve();
  expect(caret()?.hasAttribute("data-away")).toBe(false);
  store.set(
    presenceByFeatureAtom,
    new Map([
      [
        "alpha",
        [
          {
            person: USER.id,
            name: "Ada",
            role: "editor",
            slot: 1,
            sharing: false,
            claude: false,
            colour: { hue: 207 },
            away: true,
            location: { kind: "document", path: PATH, editing: true },
          },
        ],
      ],
    ]),
  );
  await Promise.resolve();
  expect(caret()?.hasAttribute("data-away")).toBe(true);
});

it.each([false, true])(
  "test_follow_restores_the_original_read_only_setting_%s",
  async (readOnly) => {
    const { store, view, move } = fixture(readOnly);
    const scroll = vi.spyOn(EditorView, "scrollIntoView");
    try {
      expect(view.state.facet(EditorState.readOnly)).toBe(readOnly);
      store.set(followTargetAtom, USER.id);
      move(7);
      await Promise.resolve();
      expect(view.state.readOnly).toBe(true);
      expect(view.state.facet(EditorView.editable)).toBe(false);
      expect(scroll).toHaveBeenLastCalledWith(7, { y: "center" });
      move(11);
      await Promise.resolve();
      expect(scroll).toHaveBeenLastCalledWith(11, { y: "center" });
      store.set(followTargetAtom, null);
      await Promise.resolve();
      expect(view.state.readOnly).toBe(readOnly);
      expect(view.state.facet(EditorView.editable)).toBe(!readOnly);
    } finally {
      scroll.mockRestore();
    }
  },
);

it("test_cursor_inside_a_hidden_marker_uses_the_nearest_drawn_boundary", async () => {
  const { caret, move, view } = fixture(false, "preview");
  move(8);
  await Promise.resolve();
  expect(caret()).not.toBeNull();
  expect(view.posAtDOM(caret()!)).toBe(9);
});

async function openHostedEditor() {
  const client = hostedClient();
  const server = serverDoc("one\ntwo\nthree");
  const live = client.acquire();
  client.opened(1);
  client.inbound(1, (encoder) => sync.writeSyncStep2(encoder, server));
  await live.synced;
  const main = document.createElement("main");
  const host = document.createElement("div");
  host.setAttribute("data-edit-mode", "");
  main.append(host);
  document.body.append(main);
  const editor = createSourceEditor(host, { doc: live.ytext.toString(), live, mode: "source" });
  cleanups.push(() => {
    editor.destroy();
    main.remove();
  });
  const view = EditorView.findFromDOM(host.querySelector<HTMLElement>(".cm-editor")!)!;
  const remote = new Awareness(server);
  function move(head: number | null) {
    const text = server.getText("text");
    const pos = head === null ? null : Y.createRelativePositionFromTypeIndex(text, head);
    remote.setLocalState({ user: USER, cursor: pos && { anchor: pos, head: pos } });
    const update = encodeAwarenessUpdate(remote, [remote.clientID]);
    client.receiveBinary(encodeFrame(FrameKind.DocAwareness, 1, update).slice().buffer);
  }
  return { store: client.store, view, move };
}

it("test_open_live_doc_locks_its_editor_while_following", async () => {
  const { store, view } = await openHostedEditor();
  expect(view.state.readOnly).toBe(false);
  store.set(followTargetAtom, USER.id);
  await Promise.resolve();
  expect(view.state.readOnly).toBe(true);
  expect(view.state.facet(EditorView.editable)).toBe(false);
  store.set(followTargetAtom, null);
  await Promise.resolve();
  expect(view.state.readOnly).toBe(false);
  expect(view.state.facet(EditorView.editable)).toBe(true);
});

it("test_hosted_cursor_takes_precedence_over_the_follow_view_anchor", async () => {
  const { store, move } = await openHostedEditor();
  await loadEditorLookup();
  store.set(followTargetAtom, USER.id);
  await Promise.resolve();
  const scroll = vi.spyOn(EditorView, "scrollIntoView");
  cleanups.push(() => scroll.mockRestore());
  expect(applyView({ anchor: { scope: null, offset: 4 }, end: null, focus: null }, true)).toBe(
    true,
  );
  expect(scroll).toHaveBeenLastCalledWith(4, { y: "start" });

  move(8);
  await Promise.resolve();
  expect(scroll).toHaveBeenLastCalledWith(8, { y: "center" });
  scroll.mockClear();
  expect(applyView({ anchor: { scope: null, offset: 0 }, end: null, focus: null }, true)).toBe(
    true,
  );
  expect(scroll).not.toHaveBeenCalled();

  move(null);
  await Promise.resolve();
  expect(applyView({ anchor: { scope: null, offset: 0 }, end: null, focus: null }, true)).toBe(
    true,
  );
  expect(scroll).toHaveBeenCalledWith(0, { y: "start" });
});
