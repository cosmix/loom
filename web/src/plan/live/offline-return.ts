import { atom } from "jotai/vanilla";
import { diff as patience } from "lib0/diff/patience";

import { z } from "@/api/zod";
import { apiPost, type ApiResult } from "@/plan/api/client";
import { store as appStore, type Store } from "@/state/store";

import { hostedDrafts, type OfflineDraft, type OfflineStore } from "./offline-store";

type Range = { start: number; end: number };
type Hunk = { start: number; end: number; insert: string };
type Merge = { text: string; overlaps: Range[] };

const encoder = new TextEncoder();
const lines = (text: string) => text.match(/[^\r\n]*(?:\r\n?|\n)|[^\r\n]+$/g) ?? [];
// similar::diff_words splits into whitespace and non-whitespace runs.
const whitespace =
  "\\u0009-\\u000d \\u0085\\u00a0\\u1680\\u2000-\\u200a\\u2028\\u2029\\u202f\\u205f\\u3000";
const wordPattern = new RegExp(`[${whitespace}]+|[^${whitespace}]+`, "g");

function hunks(base: string, side: string): Hunk[] {
  const before = lines(base);
  const offsets = [0];
  for (const line of before) offsets.push(offsets.at(-1)! + line.length);
  const result: Hunk[] = [];
  const deadline = Date.now() + 100;
  for (const change of patience(before, lines(side))) {
    const start = offsets[change.index];
    const end = offsets[change.index + change.remove.length];
    const insert = change.insert.join("");
    if (start === end || !insert || Date.now() >= deadline) {
      result.push({ start, end, insert });
      continue;
    }
    const oldWords = base.slice(start, end).match(wordPattern) ?? [];
    const newWords = insert.match(wordPattern) ?? [];
    const wordOffsets = [start];
    for (const word of oldWords) wordOffsets.push(wordOffsets.at(-1)! + word.length);
    for (const edit of patience(oldWords, newWords)) {
      result.push({
        start: wordOffsets[edit.index],
        end: wordOffsets[edit.index + edit.remove.length],
        insert: edit.insert.join(""),
      });
    }
  }
  return result;
}

function precedes(left: Hunk, right: Hunk): boolean {
  return left.end <= right.start && !(left.start === left.end && left.start === right.end);
}

function project(base: string, edits: Hunk[], start: number, end: number): string {
  let text = "";
  for (const edit of edits) {
    text += base.slice(start, edit.start) + edit.insert;
    start = edit.end;
  }
  return text + base.slice(start, end);
}

/** Apply disjoint edits independently and place live text first in each overlap. */
export function returnPlan(base: string, mine: string, theirs: string): Merge {
  if (mine === theirs) return { text: mine, overlaps: [] };
  const local = hunks(base, mine);
  const live = hunks(base, theirs);
  const merged: Merge = { text: "", overlaps: [] };
  let i = 0;
  let j = 0;
  let cursor = 0;
  let bytes = 0;
  function append(text: string) {
    merged.text += text;
    bytes += encoder.encode(text).length;
  }
  while (i < local.length && j < live.length) {
    const a = local[i];
    const b = live[j];
    const first = precedes(a, b) ? local[i++] : precedes(b, a) ? live[j++] : undefined;
    if (first) {
      append(base.slice(cursor, first.start) + first.insert);
      cursor = first.end;
      continue;
    }
    const start = Math.min(a.start, b.start);
    let end = Math.max(a.end, b.end);
    const firstLocal = i++;
    const firstLive = j++;
    for (;;) {
      const previousEnd = end;
      while (local[i]?.start < end) end = Math.max(end, local[i++].end);
      while (live[j]?.start < end) end = Math.max(end, live[j++].end);
      if (end === previousEnd) break;
    }
    const ours = project(base, local.slice(firstLocal, i), start, end);
    const current = project(base, live.slice(firstLive, j), start, end);
    append(base.slice(cursor, start));
    const overlapStart = bytes;
    append(current);
    if (ours !== current) {
      append(ours);
      merged.overlaps.push({ start: overlapStart, end: bytes });
    }
    cursor = end;
  }
  merged.text += project(base, local.slice(i).concat(live.slice(j)), cursor, base.length);
  return merged;
}

const offset = z.number().int().nonnegative();
// `merged_at_ms` is when the merge ran, right after its BeforeMerge version; the notice links to
// that version through `before_merge:<merged_at_ms>`.
const returnSchema = z.object({
  overlaps: z.array(z.object({ start: offset, end: offset })),
  merged_at_ms: offset,
});
type Overlap = Range & { merged_at_ms: number };
type ReturnResult = ApiResult<{ overlaps: Overlap[] }>;
type DraftFailure = Extract<ReturnResult, { ok: false }> & { draftText?: string; draftId?: string };
type DraftResult = ReturnResult & {
  draftText?: string;
  draftId?: string;
  otherFailures?: DraftFailure[];
  returnedOverlaps?: Overlap[];
};
const inFlight = new WeakMap<OfflineStore, Map<string, Promise<DraftResult>>>();

/** A return uses an immutable snapshot, even after an uncertain HTTP response. */
export async function returnOffline(
  path: string,
  drafts = hostedDrafts(appStore),
  isCurrent = () => true,
  includeActive = true,
): Promise<DraftResult | undefined> {
  if (!drafts || !isCurrent()) return;
  let paths = inFlight.get(drafts);
  if (!paths) {
    paths = new Map();
    inFlight.set(drafts, paths);
  }
  const failures: DraftFailure[] = [];
  const overlaps: Overlap[] = [];
  let result: DraftResult | undefined;
  for (const draft of await drafts.forReturn(path, includeActive)) {
    if (!isCurrent()) return;
    let sending = paths.get(draft.draft_id);
    if (!sending) {
      sending = postDraft(path, drafts, draft).finally(() => paths.delete(draft.draft_id));
      paths.set(draft.draft_id, sending);
    }
    result = await sending;
    if (result.ok) {
      for (const range of result.value.overlaps) overlaps.push(range);
    } else {
      failures.push(result);
    }
  }
  if (failures.length) {
    const [first, ...otherFailures] = failures;
    return { ...first, otherFailures, returnedOverlaps: overlaps };
  }
  return result && { ok: true, value: { overlaps } };
}

async function postDraft(path: string, drafts: OfflineStore, draft: OfflineDraft) {
  const { draft_id, base_hash, base_text, text } = draft;
  const result = await apiPost(
    "/api/live/return",
    { draft_id, path, base_hash, base_text, text },
    returnSchema,
    { contentType: "json" },
  );
  if (!result.ok) return { ...result, draftText: text, draftId: draft_id };
  await drafts.clear(path, draft_id);
  const { overlaps, merged_at_ms } = result.value;
  return {
    ok: true as const,
    value: { overlaps: overlaps.map((range) => ({ ...range, merged_at_ms })) },
  };
}

export function offlineRecovery(store: Store, path: string, drafts: OfflineStore) {
  const result = atom<DraftResult | null>(null);
  const pendingOverlaps: Overlap[] = [];
  return {
    result,
    persistent: drafts.persistent,
    takeOverlaps: () => pendingOverlaps.splice(0),
    mayHaveDraft: () => drafts.mayHaveDraft(path),
    async recover(includeActive = true): Promise<boolean> {
      const isCurrent = () => hostedDrafts(store) === drafts;
      const response = await returnOffline(path, drafts, isCurrent, includeActive);
      store.set(drafts.persistent, drafts.keepsAcrossReloads);
      if (response && isCurrent()) {
        const overlaps = response.ok ? response.value.overlaps : response.returnedOverlaps;
        for (const range of overlaps ?? []) pendingOverlaps.push(range);
        store.set(result, response);
      }
      return isCurrent();
    },
  };
}

export type OfflineRecovery = ReturnType<typeof offlineRecovery>;
