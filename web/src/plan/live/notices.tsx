import { useAtomValue } from "jotai/react";
import { atom } from "jotai/vanilla";
import type { JSX } from "react";
import { Link } from "react-router";
import * as Y from "yjs";

import type { DocView } from "@/plan/api/schema-files";
import type { WritingMessage } from "@/plan/api/schema-live-writing";
import { Untrusted } from "@/plan/chat/visible-controls";
import { openDiff, openHistoryDiff } from "@/plan/diff/open-diff";
import { toAddress } from "@/plan/files/address";
import type { Store } from "@/state/store";

import type { LiveDocHandle } from "./provider";

type Notice = Extract<WritingMessage, { event: "notice" }>["notice"];
type Range = { start: number; end: number };
type Anchor = { start: Y.RelativePosition; end: Y.RelativePosition };
type Passage = { id: number; notice: Notice; anchor?: Anchor };
type Mark = { anchor: Anchor; flash: boolean };

const labels: Record<Notice["kind"], string> = {
  claude_changed: "Claude changed this passage while you were editing",
  others_changed: "Others changed this passage while you were offline",
  repository_changed: "The repository changed this passage while you were editing",
  removed: "This file was removed outside the editor",
};

function anchorRange(text: Y.Text, range?: Range | null): Anchor | undefined {
  if (!range || range.start > range.end || range.start > text.length) return;
  const end = Math.min(range.end, text.length);
  return {
    start: Y.createRelativePositionFromTypeIndex(text, range.start),
    end: Y.createRelativePositionFromTypeIndex(text, end, end === range.start ? 0 : -1),
  };
}

export function resolveRange(doc: Y.Doc, anchor: Anchor): Range | undefined {
  const start = Y.createAbsolutePositionFromRelativePosition(anchor.start, doc)?.index;
  const end = Y.createAbsolutePositionFromRelativePosition(anchor.end, doc)?.index;
  if (start !== undefined && end !== undefined && start <= end) return { start, end };
}

export function createPassages(store: Store, text: Y.Text) {
  const notices = atom<Passage[]>([]);
  const removed = atom(false);
  const flashes = atom<Mark[]>([]);
  const timers = new Set<ReturnType<typeof setTimeout>>();
  const ranges = atom((get) => [
    ...get(notices).flatMap(({ anchor }) => (anchor ? [{ anchor, flash: false }] : [])),
    ...get(flashes),
  ]);
  let id = 0;
  return {
    notices,
    removed,
    ranges: () => store.get(ranges),
    onRanges: (fn: () => void) => store.sub(ranges, fn),
    addNotice(notice: Notice, range?: Range | null) {
      if (notice.kind === "removed") {
        if (store.get(removed)) return;
        store.set(removed, true);
      }
      const passage = { id: ++id, notice, anchor: anchorRange(text, range) };
      store.set(notices, (current) => [...current, passage]);
    },
    flash(range: Range, ms: number) {
      const anchor = anchorRange(text, range);
      if (!anchor) return;
      const mark = { anchor, flash: true };
      const timer = setTimeout(() => {
        timers.delete(timer);
        store.set(flashes, (current) => current.filter((entry) => entry !== mark));
      }, ms);
      timers.add(timer);
      store.set(flashes, (current) => [...current, mark]);
    },
    dismiss(id: number) {
      store.set(notices, (current) => current.filter((passage) => passage.id !== id));
    },
    close() {
      for (const timer of timers) clearTimeout(timer);
      timers.clear();
    },
  };
}

const empty = atom<Passage[]>([]);
const noResult = atom(null);
const notRemoved = atom(false);

export function useLiveRemoved(handle?: LiveDocHandle): boolean {
  return useAtomValue(handle?.writing?.removed ?? notRemoved);
}

/** File mode's diff: Claude's turn, or the version made just before a merge. */
function comparison(doc: DocView, notice: Notice): string | undefined {
  switch (notice.kind) {
    case "claude_changed":
      return openDiff("turn", doc.path, notice.turn);
    case "others_changed":
    case "repository_changed":
      return openHistoryDiff(doc.path, `before_merge:${notice.merged_at_ms}`);
    case "removed":
      return undefined;
  }
}

function PassageNotice({
  passage,
  doc,
  handle,
  onJump,
}: {
  passage: Passage;
  doc: DocView;
  handle: LiveDocHandle;
  onJump(line: number): void;
}) {
  const { notice, anchor, id } = passage;
  const href = comparison(doc, notice);
  const label = labels[notice.kind];
  function jump() {
    const range = anchor && resolveRange(handle.ydoc, anchor);
    if (range) onJump(handle.ytext.toString().slice(0, range.start).split("\n").length);
  }
  return (
    <li className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
      <span>{label}</span>
      {anchor && (
        <button type="button" className="underline" onClick={jump}>
          Go to passage
        </button>
      )}
      {href && (
        <Link className="underline" to={href}>
          Compare
        </Link>
      )}
      {notice.kind === "removed" && notice.moved_to && (
        <Link className="underline" to={toAddress(notice.moved_to)}>
          Open moved file
        </Link>
      )}
      <button
        type="button"
        className="underline"
        aria-label={`Dismiss notice: ${label}`}
        onClick={() => handle.writing?.dismiss(id)}
      >
        Dismiss
      </button>
    </li>
  );
}

function DraftNotice({ handle }: { handle?: LiveDocHandle }) {
  const result = useAtomValue(handle?.offline?.result ?? noResult);
  if (!result || result.ok) return null;
  return (
    <>
      {[result, ...(result.otherFailures ?? [])].map((failure) => (
        <div key={failure.draftId ?? "draft"} className="px-4 py-2 text-[13px]">
          <p role="status">
            <Untrusted text={failure.message} />
          </p>
          {failure.draftText !== undefined && (
            <details>
              <summary className="cursor-pointer underline">Show draft to copy</summary>
              <textarea
                aria-label="Retained draft"
                readOnly
                value={failure.draftText}
                onFocus={(event) => event.currentTarget.select()}
              />
            </details>
          )}
        </div>
      ))}
    </>
  );
}

export function LiveNotices({
  doc,
  handle,
  onJump,
}: {
  doc: DocView;
  handle?: LiveDocHandle;
  onJump(line: number): void;
}): JSX.Element | null {
  const notices = useAtomValue(handle?.writing?.notices ?? empty);
  const removed = useLiveRemoved(handle);
  return (
    <>
      <ul
        aria-label="Live editing notices"
        aria-live="polite"
        className="space-y-1 border-b border-hairline px-4 py-2 text-[13px] empty:sr-only"
      >
        {handle &&
          notices.map((passage) => (
            <PassageNotice key={passage.id} {...{ passage, doc, handle, onJump }} />
          ))}
      </ul>
      <DraftNotice handle={handle} />
      {removed && handle && (
        <button
          type="button"
          className="self-start px-4 py-2 text-[13px] underline"
          onClick={() => void navigator.clipboard?.writeText(handle.ytext.toString())}
        >
          Copy text
        </button>
      )}
    </>
  );
}
