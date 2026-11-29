import type { Nodes } from "mdast";

import { parseMarkdown } from "@/plan/markdown/markdown";

/**
 * Changed words per text node. Key: the node's `position.start.offset` in the source string
 * that was parsed. Value: `[start, end)` ranges into that node's `value`, ascending.
 */
export type WordMarks = ReadonlyMap<number, ReadonlyArray<readonly [number, number]>>;

/**
 * The LCS table costs tokens squared, so a side past this many tokens gets only the side wash.
 * Revisit if blocks this large become common and a linear-space diff is worth writing.
 */
const MAX_TOKENS = 2000;
/**
 * Below this share of shared non-whitespace tokens the pair is mostly unrelated (the block diff
 * pairs changed blocks by position), so marking nearly every word would add noise, not signal.
 */
const MIN_COMMON_SHARE = 0.3;

const TOKEN = /[\p{L}\p{N}_]+|\s+|[^\s\p{L}\p{N}_]/gu;

type Token = { text: string; node: number; start: number; end: number; space: boolean };
type Run = { offset: number; ranges: [number, number][] };

/** Text nodes in document order. Inline code and code blocks are other node types and never visited. */
function textNodes(root: Nodes, found: { offset: number; value: string }[] = []) {
  if (root.type === "text") {
    const offset = root.position?.start.offset;
    if (offset !== undefined) found.push({ offset, value: root.value });
  } else if ("children" in root) {
    for (const child of root.children) textNodes(child, found);
  }
  return found;
}

function tokensOf(nodes: { value: string }[]): Token[] {
  const tokens: Token[] = [];
  nodes.forEach((node, index) => {
    for (const match of node.value.matchAll(TOKEN)) {
      const text = match[0];
      tokens.push({
        text,
        node: index,
        start: match.index,
        end: match.index + text.length,
        space: /^\s/.test(text),
      });
    }
  });
  return tokens;
}

/** Flags, per side, the tokens that belong to a longest common subsequence of the two sides. */
function commonTokens(before: Token[], after: Token[]): [boolean[], boolean[]] {
  const width = after.length + 1;
  const table = new Uint16Array((before.length + 1) * width);
  for (let i = before.length - 1; i >= 0; i--) {
    for (let j = after.length - 1; j >= 0; j--) {
      table[i * width + j] =
        before[i].text === after[j].text
          ? table[(i + 1) * width + j + 1] + 1
          : Math.max(table[(i + 1) * width + j], table[i * width + j + 1]);
    }
  }
  const inBefore = Array.from({ length: before.length }, () => false);
  const inAfter = Array.from({ length: after.length }, () => false);
  let i = 0;
  let j = 0;
  while (i < before.length && j < after.length) {
    if (before[i].text === after[j].text) {
      inBefore[i++] = true;
      inAfter[j++] = true;
    } else if (table[(i + 1) * width + j] >= table[i * width + j + 1]) {
      i++;
    } else {
      j++;
    }
  }
  return [inBefore, inAfter];
}

/** The unmatched words as ranges, with words separated only by whitespace merged into one. */
function marksOf(
  nodes: { offset: number; value: string }[],
  tokens: Token[],
  common: boolean[],
): WordMarks {
  const runs = new Map<number, Run>();
  tokens.forEach((token, index) => {
    if (token.space || common[index]) return;
    const { offset, value } = nodes[token.node];
    const run = runs.get(token.node) ?? { offset, ranges: [] };
    const last = run.ranges.at(-1);
    if (last !== undefined && value.slice(last[1], token.start).trim() === "") {
      last[1] = token.end;
    } else {
      run.ranges.push([token.start, token.end]);
    }
    runs.set(token.node, run);
  });
  return new Map([...runs.values()].map((run) => [run.offset, run.ranges]));
}

const words = (tokens: Token[]): number => tokens.filter((token) => !token.space).length;

/**
 * The words that differ between two Markdown sources, as ranges into their text nodes, or null
 * when only the side wash should show: a side too large to compare, or two sides with little in
 * common. Offsets refer to `before` and `after` exactly as given, so pass the strings that are
 * rendered. Text nodes only: words inside inline code or a code block are not marked.
 */
export function wordMarks(
  before: string,
  after: string,
): { before: WordMarks; after: WordMarks } | null {
  const beforeNodes = textNodes(parseMarkdown(before));
  const afterNodes = textNodes(parseMarkdown(after));
  const beforeTokens = tokensOf(beforeNodes);
  const afterTokens = tokensOf(afterNodes);
  if (beforeTokens.length > MAX_TOKENS || afterTokens.length > MAX_TOKENS) return null;
  const [inBefore, inAfter] = commonTokens(beforeTokens, afterTokens);
  const widest = Math.max(words(beforeTokens), words(afterTokens));
  const shared = beforeTokens.filter((token, index) => inBefore[index] && !token.space).length;
  if (widest === 0 || shared / widest < MIN_COMMON_SHARE) return null;
  return {
    before: marksOf(beforeNodes, beforeTokens, inBefore),
    after: marksOf(afterNodes, afterTokens, inAfter),
  };
}
