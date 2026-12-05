import { act, cleanup, render, renderHook } from "@testing-library/react";
import { Provider } from "jotai/react";
import { createStore } from "jotai/vanilla";
import { createEncoder, toUint8Array } from "lib0/encoding";
import { createElement } from "react";
import { afterEach, expect, it, vi } from "vitest";
import { writeSyncStep2 } from "y-protocols/sync";
import * as Y from "yjs";

import docFixture from "@/plan/api/fixtures/files-doc.json";
import hostedFixture from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { docViewSchema } from "@/plan/api/schema-files";
import { docRel } from "@/plan/files/address";
import { useFileSocket } from "@/plan/files/api";
import { docChangedAtom } from "@/plan/files/atoms";
import { Markdown } from "@/plan/markdown";
import { planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { encodeFrame, FrameKind } from "./frames";
import { keepPlace } from "./keep-place";
import { isLiveDocOpen, openLiveDoc } from "./provider";
import { useLiveText } from "./use-live-text";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

function box(top: number, bottom: number) {
  return new DOMRect(0, top, 300, bottom - top);
}

function addBlock(root: HTMLElement, start: number, end: number, top: number, bottom: number) {
  const block = document.createElement("p");
  block.dataset.srcStart = String(start);
  block.dataset.srcEnd = String(end);
  block.getBoundingClientRect = () => box(top, bottom);
  root.append(block);
  return block;
}

function reader(source: string) {
  const scroller = document.createElement("section");
  const root = document.createElement("article");
  scroller.append(root);
  scroller.getBoundingClientRect = () => box(100, 400);
  scroller.scrollTop = 100;
  const ydoc = new Y.Doc();
  const ytext = ydoc.getText("text");
  ytext.insert(0, source);
  const remote = new Y.Doc();
  Y.applyUpdate(remote, Y.encodeStateAsUpdate(ydoc));
  const edit = (index: number, text: string) => {
    remote.getText("text").insert(index, text);
    Y.applyUpdate(ydoc, Y.encodeStateAsUpdate(remote, Y.encodeStateVector(ydoc)));
  };
  const dispose = () => {
    ydoc.destroy();
    remote.destroy();
  };
  return { scroller, root, handle: { ydoc, ytext }, edit, dispose };
}

it("test_keep_place_reads_the_scroller_layout_once_per_frame", async () => {
  vi.useFakeTimers();
  const { scroller, handle, edit, dispose } = reader("Intro\n\nRead here");
  const stop = keepPlace(scroller, handle);
  try {
    // No block is in view, so no anchor is kept and only the frame gate limits the reads.
    const read = vi.spyOn(scroller, "getBoundingClientRect");
    edit(0, "a");
    edit(0, "b");
    edit(0, "c");
    expect(read).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(100);
    read.mockClear();
    edit(0, "d");
    expect(read).toHaveBeenCalledTimes(1);
  } finally {
    stop();
    dispose();
  }
});

it("test_keep_place_after_batched_insertions_above_viewport", async () => {
  const { scroller, root, handle, edit, dispose } = reader("😀 intro\n\nRead here");
  const stop = keepPlace(scroller, handle);
  try {
    addBlock(root, 0, 8, 20, 90);
    addBlock(root, 10, 19, 95, 155);
    edit(0, "One\n\n");
    edit(0, "Two\n\n");
    root.replaceChildren();
    addBlock(root, 10, 18, 75, 135);
    addBlock(root, 20, 29, 155, 215);
    await Promise.resolve();
    expect(scroller.scrollTop).toBe(160);
  } finally {
    stop();
    dispose();
  }
});

it("test_keep_place_in_excerpt_after_edit_before_its_source", () => {
  const { scroller, root, handle, edit, dispose } = reader("Head\n\nRead here");
  let base = 6;
  const stop = keepPlace(scroller, handle, { root, offsetOf: () => base });
  try {
    addBlock(root, 0, 9, 110, 150);
    edit(0, "A new line\n");
    root.replaceChildren();
    base += 11;
    addBlock(root, 0, 9, 130, 170);
    stop.restore();
    expect(scroller.scrollTop).toBe(120);
    stop.restore();
    expect(scroller.scrollTop).toBe(120);
  } finally {
    stop();
    dispose();
  }
});

it("test_render_source_ranges_on_existing_markdown_blocks", () => {
  const source =
    "# Heading\n\n😀 Intro\n\n- Item\n\n> Quote\n\n```js\ncode\n```\n\n| Table |\n| --- |\n\n---";
  const { container } = render(
    createElement(Markdown, {
      source,
      path: "doc/product/demo.md",
      sections: [{ level: 1, title: "Heading", anchor: "heading", start_line: 1, end_line: 15 }],
      onNavigate: () => {},
      docPaths: new Set<string>(),
      anchorsOf: () => null,
    }),
  );
  const ranged = [...container.querySelectorAll<HTMLElement>("[data-src-start][data-src-end]")];
  expect(
    ranged.map((block) => [
      block.tagName,
      source.slice(Number(block.dataset.srcStart), Number(block.dataset.srcEnd)),
    ]),
  ).toEqual([
    ["H1", "# Heading"],
    ["P", "😀 Intro"],
    ["UL", "- Item"],
    ["LI", "- Item"],
    ["BLOCKQUOTE", "> Quote"],
    ["P", "Quote"],
    ["PRE", "```js\ncode\n```"],
    ["TABLE", "| Table |\n| --- |"],
    ["HR", "---"],
  ]);
});

function liveReader(hosted: boolean) {
  vi.useFakeTimers({ toFake: ["requestAnimationFrame", "cancelAnimationFrame"] });
  const doc = docViewSchema.parse(docFixture);
  const path = docRel(doc.path);
  const store = createStore();
  const socket = fakePlanSocket();
  store.set(planSocketAtom, socket.socket);
  if (hosted) store.set(serverInfoAtom, serverInfoSchema.parse(hostedFixture));
  const root = { current: null };
  const reader = renderHook(() => useLiveText(doc, root), {
    wrapper: ({ children }) => createElement(Provider, { store }, children),
  });
  const sync = async (channel: number, text: string) => {
    socket.receive({
      type: "live",
      event: "opened",
      path,
      channel,
      incarnation: "test",
      editable: true,
    });
    const remote = new Y.Doc();
    remote.getText("text").insert(0, text);
    const encoder = createEncoder();
    writeSyncStep2(encoder, remote);
    socket.receiveBinary(
      encodeFrame(FrameKind.Sync, channel, toUint8Array(encoder)).slice().buffer,
    );
    remote.destroy();
    await act(async () => {});
    act(() => vi.advanceTimersToNextFrame());
  };
  return { doc, path, store, socket, reader, sync };
}

it("test_publish_live_text_once_per_frame_and_follow_replacements", async () => {
  const { doc, path, store, socket, reader, sync } = liveReader(true);
  expect(isLiveDocOpen(store, path)).toBe(true);
  expect(reader.result.current).toBeUndefined();
  await sync(1, doc.text);
  expect(reader.result.current?.text).toBe(doc.text);
  const handle = openLiveDoc(store, path);
  const titleAt = doc.text.indexOf("Purpose");
  const requestedFrame = vi.spyOn(globalThis, "requestAnimationFrame");
  handle.ytext.insert(titleAt + "Purpose".length, " revised");
  handle.ytext.insert(0, "Intro\n\n");
  handle.close();
  expect(requestedFrame).toHaveBeenCalledTimes(1);
  expect(reader.result.current?.text).toBe(doc.text);
  act(() => vi.advanceTimersToNextFrame());
  expect(reader.result.current?.text).toContain("## Purpose revised");
  expect(reader.result.current?.sections[0]).toMatchObject({ anchor: "purpose", start_line: 5 });

  socket.receive({ type: "live", event: "edit_refused", channel: 1, reason: "role" });
  await sync(2, doc.text.replace("Text", "Accepted"));
  expect(reader.result.current?.text).toContain("Accepted");
  reader.unmount();
  expect(isLiveDocOpen(store, path)).toBe(false);
  expect(socket.sent.at(-1)).toEqual({ type: "live", command: "close", channel: 2 });
});

it("test_skip_live_document_in_solo_mode", () => {
  const { reader, socket } = liveReader(false);
  expect(reader.result.current).toBeUndefined();
  expect(socket.sent).toEqual([]);
});

it("test_ignore_doc_changed_while_hosted_document_has_live_reader", () => {
  vi.stubGlobal("fetch", vi.fn().mockReturnValue(new Promise(() => {})));
  const { doc, reader, socket, store } = liveReader(true);
  renderHook(() => useFileSocket(store));
  const change = { type: "doc_changed", path: doc.path, hash: "sha256:new" } as const;
  expect(socket.sent).toHaveLength(1);
  socket.receive({
    type: "live",
    event: "opened",
    path: docRel(doc.path),
    channel: 1,
    incarnation: "test",
    editable: false,
  });
  socket.receive(change);
  expect(store.get(docChangedAtom)[doc.path]).toBeUndefined();
  reader.unmount();
  socket.receive(change);
  expect(store.get(docChangedAtom)[doc.path]).toBe(change.hash);
});
