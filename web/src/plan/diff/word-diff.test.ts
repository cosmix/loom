import { describe, expect, it } from "vitest";

import { wordMarks, type WordMarks } from "./word-diff";

/** The marked words of a side, in document order, read back out of the source it was parsed from. */
function marked(marks: WordMarks, source: string): string[] {
  const found: string[] = [];
  for (const [offset, ranges] of marks) {
    // The text node's value starts at its source offset in these plain-text fixtures.
    for (const [start, end] of ranges) found.push(source.slice(offset + start, offset + end));
  }
  return found;
}

function words(before: string, after: string): { before: string[]; after: string[] } {
  const result = wordMarks(before, after);
  if (result === null) throw new Error("expected word marks");
  return { before: marked(result.before, before), after: marked(result.after, after) };
}

describe("wordMarks", () => {
  it("marks exactly the changed word on each side", () => {
    expect(words("The quick brown fox jumps over it", "The quick red fox jumps over it")).toEqual({
      before: ["brown"],
      after: ["red"],
    });
  });

  it("merges neighbouring changed words into one range", () => {
    const before = "Keep this and then drop all of these words and keep that";
    const after = "Keep this and then take most of those words and keep that";
    const result = wordMarks(before, after);
    expect(words(before, after)).toEqual({
      before: ["drop all", "these"],
      after: ["take most", "those"],
    });
    expect([...(result?.before.values() ?? [])][0]).toHaveLength(2);
  });

  it("marks only the after side for an insertion", () => {
    const result = wordMarks("One two three", "One two extra three");
    expect(result?.before.size).toBe(0);
    expect(marked(result?.after ?? new Map(), "One two extra three")).toEqual(["extra"]);
  });

  it("marks nothing for a whitespace-only change", () => {
    const result = wordMarks("One two three", "One  two   three");
    expect(result?.before.size).toBe(0);
    expect(result?.after.size).toBe(0);
  });

  it("returns null for unrelated texts", () => {
    expect(wordMarks("alpha beta gamma delta", "one two three four")).toBeNull();
  });

  it("returns null when a side is past the token cap", () => {
    const long = Array.from({ length: 1100 }, (_, i) => `w${i}`).join(" ");
    expect(wordMarks(long, `${long} extra`)).toBeNull();
    expect(wordMarks("a b c", "a b d")).not.toBeNull();
  });

  it("keys ranges by the offset in the source it was given, definitions prefix included", () => {
    const prefix = "[ref]: https://example.com\n\n";
    const before = `${prefix}Read the old [guide][ref] today`;
    const after = `${prefix}Read the new [guide][ref] today`;
    expect(words(before, after)).toEqual({ before: ["old"], after: ["new"] });
    const result = wordMarks(before, after);
    // The first text node of the paragraph starts right after the prefix.
    expect(result?.before.get(prefix.length)).toEqual([[9, 12]]);
  });

  it("marks words inside emphasis, a list item and a table cell", () => {
    expect(words("Some *old* words stay here", "Some *new* words stay here")).toEqual({
      before: ["old"],
      after: ["new"],
    });
    expect(
      words("- keep this item\n- first value here", "- keep this item\n- second value here"),
    ).toEqual({ before: ["first"], after: ["second"] });
    const table = (cell: string): string => `| head | other |\n| --- | --- |\n| ${cell} | stays |`;
    expect(words(table("left"), table("right"))).toEqual({ before: ["left"], after: ["right"] });
  });

  it("leaves inline code whole", () => {
    const result = wordMarks("Run `old thing` now please", "Run `new thing` now please");
    expect(result?.before.size).toBe(0);
    expect(result?.after.size).toBe(0);
  });
});
