import type { DiffBlock } from "@/plan/diff/block-diff";
import type { DiffSide } from "@/plan/diff/definitions";

type Position = Record<DiffSide, number>;
type Sources = Partial<Record<DiffSide, string | null>>;
export type DiffPositions = ReadonlyMap<DiffBlock, Position>;

/** Block positions must include the gaps between blocks, including the ones the view folds. */
export function diffPositions(blocks: DiffBlock[], sources: Sources): DiffPositions {
  const next = { before: 0, after: 0 };
  return new Map(
    blocks.map((block) => {
      const starts = { ...next };
      for (const side of ["before", "after"] as const) {
        const text = block[side];
        if (text === null) continue;
        const source = sources[side];
        const start = source?.indexOf(text, next[side]) ?? -1;
        if (start >= 0) starts[side] = start;
        // A block-only caller has already lost the original separators.
        next[side] = starts[side] + text.length + (source == null ? 2 : 0);
      }
      return [block, starts];
    }),
  );
}

export function diffPointerRun(
  positions: DiffPositions | null,
  block: DiffBlock,
  side: DiffSide,
  definitions: string,
) {
  const start = positions?.get(block)?.[side];
  if (start === undefined) return {};
  const prefix = definitions && block[side]?.includes("[") ? definitions.length + 2 : 0;
  return { "data-pointer-side": side, "data-pointer-base": start - prefix };
}

export function diffPointerFold(
  positions: DiffPositions | null,
  blocks: DiffBlock[],
  open: boolean,
) {
  if (!positions || open) return {};
  const bounds = (side: DiffSide) => {
    const start = positions.get(blocks[0])![side];
    const last = blocks[blocks.length - 1];
    return `${start},${positions.get(last)![side] + (last[side]?.length ?? 0)}`;
  };
  return {
    "data-pointer-fold": "",
    "data-pointer-before": bounds("before"),
    "data-pointer-after": bounds("after"),
  };
}
