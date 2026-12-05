import { afterEach, expect, it, vi } from "vitest";

import { returnOffline, returnPlan } from "./offline-return";
import { createMemoryStore } from "./offline-store";

afterEach(() => vi.unstubAllGlobals());

it.each([
  ["a b c\r\n", "A b c\r\n", "a b C\r\n", "A b C\r\n", []],
  ["α\nβ\n", "inserted\nα\nβ\n", "β\n", "inserted\nβ\n", []],
  ["a b c", "a B c", "a β c", "a βB c", [{ start: 2, end: 5 }]],
  ["", "é", "🦀", "🦀é", [{ start: 0, end: 6 }]],
  [
    "head\nalpha\ntail\n",
    "head\ntail\n",
    "head\nBETA\ntail\n",
    "head\nBETA\ntail\n",
    [{ start: 5, end: 10 }],
  ],
  [
    "head a\tb c\ntail\n",
    "head ours\ntail\n",
    "head A\tb C\ntail\n",
    "head A\tb Cours\ntail\n",
    [{ start: 5, end: 14 }],
  ],
  [
    "first\nsame\nlast\n",
    "extra\nfirst\nSAME\nlast\n",
    "first\nSAME\nlast\n",
    "extra\nfirst\nSAME\nlast\n",
    [],
  ],
  ["original", "same", "same", "same", []],
])("merges %j with local %j and live %j", (base, mine, theirs, text, overlaps) => {
  expect(returnPlan(base, mine, theirs)).toEqual({ text, overlaps });
});

it.each(["hello offline", "hello \t"])(
  "keeps the draft %j until a return receipt",
  async (mine) => {
    const path = "product/f/a.md";
    const drafts = createMemoryStore();
    await drafts.save(path, { base: "hello \t", mine });
    const saved = await drafts.take(path);
    const overlaps = [{ start: 0, end: 5 }];
    const merged_at_ms = 1_760_000_000_123;
    const fetch = vi
      .fn<typeof globalThis.fetch>()
      .mockResolvedValueOnce(
        Response.json({ error: "forbidden", message: "Viewer" }, { status: 403 }),
      )
      .mockResolvedValueOnce(Response.json({ overlaps, merged_at_ms }));
    vi.stubGlobal("fetch", fetch);

    expect(await returnOffline(path, drafts)).toMatchObject({
      ok: false,
      status: 403,
      message: "Viewer",
    });
    expect(await returnOffline(path, drafts)).toEqual({
      ok: true,
      value: { overlaps: [{ start: 0, end: 5, merged_at_ms }] },
    });
    for (const [url, options] of fetch.mock.calls) {
      expect(url).toBe("/api/live/return");
      expect(options).toMatchObject({ method: "POST", credentials: "same-origin" });
      expect(JSON.parse(String(options?.body))).toEqual({
        draft_id: saved?.draft_id,
        path,
        base_hash: "sha256:2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824",
        base_text: "hello \t",
        text: mine,
      });
    }
    expect(fetch).toHaveBeenCalledTimes(2);
    expect(await drafts.take(path)).toBeUndefined();
  },
);
