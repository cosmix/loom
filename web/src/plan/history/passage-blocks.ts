import type { DiffBlock } from "@/plan/diff/block-diff";
import { diffPositions } from "@/plan/live/pointer-diff";

import type { Passage } from "./api";

type Side = "before" | "after";
type Range = Passage[Side];

/** Map just the requested UTF-8 boundaries. JS source and Markdown positions use UTF-16. */
function stringOffsets(text: string, ranges: Range[]): Map<number, number> {
  const pending = [...new Set(ranges.flat())].sort((a, b) => a - b);
  const offsets = new Map<number, number>();
  let char = 0;
  let byte = 0;
  for (const boundary of pending) {
    while (byte < boundary && char < text.length) {
      const code = text.codePointAt(char)!;
      byte += code < 0x80 ? 1 : code < 0x800 ? 2 : code < 0x10000 ? 3 : 4;
      char += code < 0x10000 ? 1 : 2;
    }
    if (byte === boundary) offsets.set(byte, char);
  }
  return offsets;
}

export function passageText(text: string, range: Range): string | undefined {
  const offsets = stringOffsets(text, [range]);
  const start = offsets.get(range[0]);
  const end = offsets.get(range[1]);
  if (start !== undefined && end !== undefined) return text.slice(start, end);
}

function intervals(passages: Passage[], text: string, side: Side) {
  const offsets = stringOffsets(
    text,
    passages.map((passage) => passage[side]),
  );
  const sorted = passages
    .flatMap((passage) => {
      const [first, last] = passage[side];
      const start = offsets.get(first);
      const end = offsets.get(last);
      return start !== undefined && end !== undefined && start < end
        ? [{ start, end, passage }]
        : [];
    })
    .sort((a, b) => a.start - b.start);
  let maxEnd = 0;
  return sorted.map((range) => {
    maxEnd = Math.max(maxEnd, range.end);
    return { ...range, maxEnd };
  });
}

function matched(ranges: ReturnType<typeof intervals>, start: number, length: number) {
  // A replacement may have several author runs with overlapping before ranges.
  let low = 0;
  let high = ranges.length;
  while (low < high) {
    const mid = Math.floor((low + high) / 2);
    if (ranges[mid].maxEnd <= start) low = mid + 1;
    else high = mid;
  }
  const result: Passage[] = [];
  for (let i = low; i < ranges.length && ranges[i].start < start + length; i++) {
    if (ranges[i].end > start) result.push(ranges[i].passage);
  }
  return result;
}

export function passagesByBlock(
  blocks: DiffBlock[],
  passages: Passage[],
  before: string,
  after: string,
) {
  const positions = diffPositions(blocks, { before, after });
  const beforeRanges = intervals(passages, before, "before");
  const afterRanges = intervals(passages, after, "after");
  return blocks.flatMap((block) => {
    if (block.kind === "same") return [];
    const start = positions.get(block)!;
    const added = block.after === null ? [] : matched(afterRanges, start.after, block.after.length);
    const removed =
      block.before === null ? [] : matched(beforeRanges, start.before, block.before.length);
    const deletions = removed.filter(({ after: [first, last] }) => first === last);
    return [
      { block, passages: [...new Set([...added, ...deletions, ...(added.length ? [] : removed)])] },
    ];
  });
}
