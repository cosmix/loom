import "fake-indexeddb/auto";
import { createStore } from "jotai/vanilla";
import { afterEach, expect, it, vi } from "vitest";
import * as Y from "yjs";

import { returnOffline } from "./offline-return";
import { createMemoryStore, OfflineStore, trackOfflineEdits } from "./offline-store";

const PATH = "product/f/a.md";

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  sessionStorage.clear();
  localStorage.clear();
});

it("keeps a memory copy when IndexedDB is blocked", async () => {
  vi.spyOn(indexedDB, "open").mockImplementation(() => {
    throw new DOMException("Blocked", "SecurityError");
  });
  const drafts = new OfflineStore("blocked", "ada", sessionStorage);
  await drafts.save(PATH, { base: "base", mine: "edited" });
  expect(drafts.keepsAcrossReloads).toBe(false);
  expect(await drafts.take(PATH)).toMatchObject({ base_text: "base", text: "edited" });
});

it("reloads only the draft owned by this project, person and tab", async () => {
  // The two Storage instances model separate tabs sharing one IndexedDB database.
  const first = new OfflineStore("p", "ada", sessionStorage);
  const second = new OfflineStore("p", "ada", localStorage);
  await first.save(PATH, { base: "base", mine: "one" });
  await second.save(PATH, { base: "base", mine: "two" });

  const reloaded = new OfflineStore("p", "ada", sessionStorage);
  const own = await reloaded.take(PATH);
  const other = await second.take(PATH);
  expect(own?.text).toBe("one");
  expect(other?.text).toBe("two");
  expect(own?.draft_id).not.toBe(other?.draft_id);
  expect(await new OfflineStore("q", "ada", sessionStorage).take(PATH)).toBeUndefined();
  expect(await new OfflineStore("p", "bo", sessionStorage).take(PATH)).toBeUndefined();
  expect(await reloaded.take(PATH)).toEqual(own);
});

it("flushes on hide and advances the stored base only to the covered checkpoint", async () => {
  const drafts = new OfflineStore("checkpoints", "ada", sessionStorage);
  const ydoc = new Y.Doc();
  const ytext = ydoc.getText("text");
  const ack = vi.fn<(vector: Uint8Array) => void>();
  const onAck = vi.fn((listener: (vector: Uint8Array) => void) => {
    ack.mockImplementation(listener);
    return () => ack.mockReset();
  });
  const tracker = trackOfflineEdits({ path: PATH, ytext, ydoc, onAck }, createStore(), drafts);
  try {
    ytext.insert(0, "base");
    tracker.remoteEdit();
    ytext.insert(4, " first");
    const first = Y.encodeStateVector(ydoc);
    tracker.localEdit(10);
    tracker.sent();
    ytext.insert(10, " second");
    tracker.localEdit(17);
    tracker.sent();

    window.dispatchEvent(new Event("pagehide"));
    expect(await drafts.take(PATH)).toMatchObject({ base_text: "base", text: "base first second" });
    ack(first);
    window.dispatchEvent(new Event("pagehide"));
    expect(await drafts.take(PATH)).toMatchObject({
      base_text: "base first",
      text: "base first second",
    });
  } finally {
    tracker.close();
    ydoc.destroy();
  }
});

it("keeps the same draft available after a failed POST", async () => {
  const drafts = createMemoryStore();
  await drafts.save(PATH, { base: "base", mine: "offline" });
  const saved = await drafts.take(PATH);
  vi.stubGlobal(
    "fetch",
    vi
      .fn()
      .mockResolvedValue(
        Response.json({ error: "conflict", message: "The file is locked" }, { status: 409 }),
      ),
  );
  expect(await returnOffline(PATH, drafts)).toMatchObject({
    ok: false,
    status: 409,
    message: "The file is locked",
  });
  expect(await drafts.take(PATH)).toEqual(saved);
});
