import * as decoding from "lib0/decoding";
import * as sync from "y-protocols/sync";
import { expect, it, vi } from "vitest";

import { decodeFrame } from "./frames";
import { resolveRange } from "./notices";
import { hostedDrafts } from "./offline-store";
import type { LiveDocHandle } from "./provider";
import { close, hostedClient, OPEN, PATH, serverDoc } from "./provider-test-client";

it("returns this tab's stored draft before opening a reloaded replica", async () => {
  const previous = hostedClient();
  await hostedDrafts(previous.store)!.save(PATH, { base: "base", mine: "offline" });
  const fetch = vi.fn().mockResolvedValue(Response.json({ overlaps: [], merged_at_ms: 1 }));
  vi.stubGlobal("fetch", fetch);
  const client = hostedClient();
  client.acquire();
  expect(client.sent).toEqual([]);
  await vi.waitFor(() => expect(client.sent).toEqual([OPEN]));
  expect(fetch).toHaveBeenCalledTimes(1);
  expect(await hostedDrafts(client.store)!.take(PATH)).toBeUndefined();
});

it("opens after a failed return and retries the kept draft on reconnect", async () => {
  const client = hostedClient();
  const handle = client.acquire();
  const server = serverDoc("base");
  client.opened(1);
  client.inbound(1, (encoder) => sync.writeSyncStep2(encoder, server));
  await handle.synced;
  client.setPhase("reconnecting");
  handle.ytext.insert(4, " offline");
  const fetch = vi
    .fn()
    .mockResolvedValueOnce(
      Response.json({ error: "locked", message: "File locked" }, { status: 409 }),
    )
    .mockResolvedValueOnce(Response.json({ overlaps: [], merged_at_ms: 1 }));
  vi.stubGlobal("fetch", fetch);
  const replaced = vi.fn<(next: LiveDocHandle) => void>();
  handle.onReplaced(replaced);
  client.setPhase("open");
  client.resync();
  client.opened(2, "second");
  const next = replaced.mock.calls[0][0];
  await vi.waitFor(() =>
    expect(client.store.get(next.offline!.result)).toMatchObject({
      ok: false,
      status: 409,
      message: "File locked",
    }),
  );
  expect(client.sent).toEqual([OPEN, OPEN, close(2), OPEN]);
  client.opened(3, "second");
  client.inbound(3, (encoder) => sync.writeSyncStep2(encoder, server));
  await next.synced;
  next.ytext.insert(4, " later");
  window.dispatchEvent(new Event("pagehide"));
  const later = await hostedDrafts(client.store)!.take(PATH);
  expect(later?.text).toBe("base later");
  expect(later?.draft_id).not.toBe(JSON.parse(fetch.mock.calls[0][1].body).draft_id);

  client.setPhase("reconnecting");
  client.setPhase("open");
  client.resync();
  await vi.waitFor(() => expect(fetch).toHaveBeenCalledTimes(2));
  const [first, retry] = fetch.mock.calls;
  expect(first[1].body).toBe(retry[1].body);
});

it("returns unacknowledged edits when a retired channel refuses an update", async () => {
  const client = hostedClient();
  const old = client.acquire();
  const server = serverDoc("base");
  client.opened(1);
  client.inbound(1, (encoder) => sync.writeSyncStep2(encoder, server));
  await old.synced;
  old.ytext.insert(4, " typed");
  const fetch = vi.fn().mockResolvedValue(Response.json({ overlaps: [], merged_at_ms: 1 }));
  vi.stubGlobal("fetch", fetch);
  client.receive({ type: "live", event: "edit_refused", channel: 1, reason: "invalid" });

  await vi.waitFor(() => expect(fetch).toHaveBeenCalledTimes(1));
  expect(JSON.parse(fetch.mock.calls[0][1].body)).toMatchObject({
    base_text: "base",
    text: "base typed",
  });
});

function syncAfterRefusal(
  client: ReturnType<typeof hostedClient>,
  server: ReturnType<typeof serverDoc>,
  editable: boolean,
) {
  client.opened(3, "first", editable);
  client.sendBinary.mockClear();
  client.inbound(3, (encoder) => sync.writeSyncStep1(encoder, server));
  expect(client.sendBinary).toHaveBeenCalledTimes(editable ? 1 : 0);
  if (editable) {
    const frame = decodeFrame(client.sendBinary.mock.calls[0][0])!;
    const decoder = decoding.createDecoder(frame.payload);
    expect(decoding.readVarUint(decoder)).toBe(sync.messageYjsSyncStep2);
    sync.readSyncStep2(decoder, server, "replacement");
    expect(server.getText("text").toString()).toBe("base");
  }
  client.inbound(3, (encoder) => sync.writeSyncStep2(encoder, server));
}

it.each(["locked", "too_large", "role"] as const)(
  "test_keep_offline_draft_after_%s_refusal",
  async (reason) => {
    const client = hostedClient();
    const old = client.acquire();
    const server = serverDoc("base");
    client.opened(1);
    client.inbound(1, (encoder) => sync.writeSyncStep2(encoder, server));
    await old.synced;
    client.setPhase("reconnecting");
    old.ytext.insert(4, " refused");
    window.dispatchEvent(new Event("pagehide"));
    const drafts = hostedDrafts(client.store)!;
    const saved = await drafts.take(PATH);
    expect(saved).toMatchObject({ base_text: "base", text: "base refused" });
    client.setPhase("open");
    client.resync();
    client.opened(2, "first", reason === "too_large");
    client.sendBinary.mockClear();
    client.inbound(2, (encoder) => sync.writeSyncStep1(encoder, server));
    expect(client.sendBinary).toHaveBeenCalledTimes(1);

    const status = reason === "role" ? 403 : 409;
    const denied = Response.json({ error: reason, message: reason }, { status });
    const fetch = vi.fn().mockResolvedValue(denied);
    vi.stubGlobal("fetch", fetch);
    client.receive({ type: "live", event: "edit_refused", channel: 2, reason });
    const next = client.acquire();
    await vi.waitFor(() => expect(client.sent).toEqual([OPEN, OPEN, close(2), OPEN]));
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(await drafts.take(PATH)).toEqual(saved);
    expect(client.store.get(next.offline!.result)).toMatchObject({
      status,
      draftText: saved!.text,
    });
    syncAfterRefusal(client, server, reason === "too_large");
    await next.synced;
    expect(next.ytext.toString()).toBe("base");
    next.ytext.insert(4, " later");
    window.dispatchEvent(new Event("pagehide"));
    const later = await hostedDrafts(client.store)!.take(PATH);
    expect(later?.text).toBe("base later");
    expect(later?.draft_id).not.toBe(saved!.draft_id);
  },
);

it("reopens on a 403 after reload and later returns both draft ids", async () => {
  const initial = hostedClient();
  await hostedDrafts(initial.store)!.save(PATH, { base: "base", mine: "old draft" });
  const denied = () => Response.json({ error: "forbidden", message: "Viewer" }, { status: 403 });
  const fetch = vi
    .fn()
    .mockResolvedValueOnce(denied())
    .mockResolvedValueOnce(denied())
    .mockImplementation(() => Promise.resolve(Response.json({ overlaps: [], merged_at_ms: 1 })));
  vi.stubGlobal("fetch", fetch);
  const firstReload = hostedClient();
  const doc = firstReload.acquire();
  await vi.waitFor(() => expect(firstReload.sent).toEqual([OPEN]));
  expect(firstReload.store.get(doc.offline!.result)).toMatchObject({
    status: 403,
    draftText: "old draft",
  });
  const server = serverDoc("base");
  firstReload.opened(1);
  firstReload.inbound(1, (encoder) => sync.writeSyncStep2(encoder, server));
  await doc.synced;
  doc.ytext.insert(4, " later");
  window.dispatchEvent(new Event("pagehide"));
  await hostedDrafts(firstReload.store)!.take(PATH);

  const secondReload = hostedClient();
  secondReload.acquire();
  await vi.waitFor(() => expect(secondReload.sent).toEqual([OPEN]));
  expect(fetch).toHaveBeenCalledTimes(3);
  secondReload.opened(1);
  secondReload.resync();
  await vi.waitFor(() => expect(fetch).toHaveBeenCalledTimes(4));
  const requests = fetch.mock.calls.map(([, options]) => JSON.parse(options.body));
  expect(requests[0]).toEqual(requests[1]);
  expect(requests[0]).toEqual(requests[3]);
  expect(requests[2].text).toBe("base later");
  expect(requests[2].draft_id).not.toBe(requests[0].draft_id);
});

it.each(["first", "rebuilt"])("test_anchor_retry_overlaps_after_sync_%s", async (incarnation) => {
  const client = hostedClient();
  await hostedDrafts(client.store)!.save(PATH, { base: "x", mine: "edited" });
  const range = { start: 4, end: 9 };
  const fetch = vi
    .fn()
    .mockResolvedValueOnce(Response.json({ error: "locked", message: "Locked" }, { status: 409 }))
    .mockResolvedValueOnce(Response.json({ overlaps: [range], merged_at_ms: 1 }));
  vi.stubGlobal("fetch", fetch);
  const old = client.acquire();
  await vi.waitFor(() => expect(client.sent).toEqual([OPEN]));
  const server = serverDoc("base");
  client.opened(1);
  client.inbound(1, (encoder) => sync.writeSyncStep2(encoder, server));
  await old.synced;
  client.resync();
  await vi.waitFor(() => expect(client.sent).toEqual([OPEN, OPEN]));
  expect(client.store.get(old.writing!.notices)).toEqual([]);
  client.opened(2, incarnation);
  const next = client.acquire();
  const channel = next === old ? 2 : 3;
  if (next !== old) {
    await vi.waitFor(() => expect(client.sent).toEqual([OPEN, OPEN, close(2), OPEN]));
    client.opened(channel, incarnation);
  }
  server.getText("text").insert(4, "added");
  const syncMerged = () =>
    client.inbound(channel, (encoder) => sync.writeSyncStep2(encoder, server));
  syncMerged();
  syncMerged();
  const ranges = next.writing!.ranges();
  expect(ranges).toHaveLength(1);
  expect(resolveRange(next.ydoc, ranges[0].anchor)).toEqual(range);
  expect(fetch).toHaveBeenCalledTimes(2);
});
