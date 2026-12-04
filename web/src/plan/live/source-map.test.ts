import { cleanup } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";

import { renderMarkdown } from "@/plan/markdown/render-test-utils";

import { offsetAt, pointAt } from "./source-map";

afterEach(cleanup);

function expectRoundTrip(
  root: Element,
  source: string,
  word: string,
  start = source.indexOf(word),
) {
  expect(start, word).toBeGreaterThanOrEqual(0);
  for (let i = 0; i < word.length; i++) {
    const point = pointAt(root, start + i);
    expect(point, word).not.toBeNull();
    expect(point!.node.textContent?.[point!.offset]).toBe(word[i]);
    expect(offsetAt(point!.node, point!.offset)).toBe(start + i);
  }
}

it("test_round_trip_through_markdown_elements", () => {
  const source = [
    "# Heading",
    "",
    "Some **bold**, *italic*, [linked](#heading), and `` padded ``.",
    "",
    "```js escaped\\*meta",
    "const 🌻 = '&amp;';",
    "```",
    "",
    "| Column | Table code |",
    "| ------ | ---------- |",
    "| Cell   | `a\\|b`     |",
  ].join("\n");
  const { container } = renderMarkdown(source);
  for (const word of ["Heading", "bold", "italic", "linked", "padded", "🌻", "Cell", "'&amp;'"]) {
    expectRoundTrip(container, source, word);
  }
  expectRoundTrip(container, source, "b", source.indexOf("|b`") + 1);
  expect(pointAt(container, source.indexOf("escaped"))).toBeNull();
  expect(pointAt(container, source.indexOf("#heading"))).toBeNull();
});

it("test_round_trip_after_entities_escapes_and_gfm_autolinks", () => {
  const source = "\\*start &amp;amp; &#x1F33B; tail https&#58;//example.test suffix";
  const { container } = renderMarkdown(source);
  expect(container.textContent).toBe("*start &amp; 🌻 tail https://example.test suffix");
  for (const word of ["start", "tail", "example.test", "suffix"]) {
    expectRoundTrip(container, source, word);
  }
  expectRoundTrip(container, source, "*", 0);
  expectRoundTrip(container, source, "&", source.indexOf("&amp;"));
  const emoji = pointAt(container, source.indexOf("&#x1F33B;"));
  expect(emoji?.node.textContent?.slice(emoji.offset, emoji.offset + 2)).toBe("🌻");
  expect(offsetAt(emoji!.node, emoji!.offset + 1)).toBeGreaterThan(source.indexOf("&#x1F33B;"));
  expect(pointAt(container, offsetAt(emoji!.node, emoji!.offset + 1)!)).toEqual({
    node: emoji!.node,
    offset: emoji!.offset + 1,
  });
});

it("test_round_trip_in_crlf_container_blocks", () => {
  const source = "> Alpha\r\n> second\r\n>\r\n> ```\r\n> code\r\n> next\r\n> ```";
  const { container } = renderMarkdown(source);
  for (const word of ["Alpha\r\n", "second", "code\r\n", "next"]) {
    expectRoundTrip(container, source, word);
  }
  expect(pointAt(container, source.indexOf("> second"))).toBeNull();
});

it("test_round_trip_in_indented_code", () => {
  const source = "    first\n        second";
  const { container } = renderMarkdown(source);
  expect(container.querySelector("code")?.textContent).toBe("first\n    second");
  expectRoundTrip(container, source, "first");
  expectRoundTrip(container, source, "    second", source.indexOf("second") - 4);
});

it("test_round_trip_across_search_and_diff_marks", () => {
  const source = "Before changed &amp; after";
  const { container } = renderMarkdown(source, {
    marks: ["changed"],
    wordMarks: new Map([[0, [[7, 14]]]]),
  });
  const paragraph = container.querySelector("p")!;
  const mark = paragraph.querySelector(".diff-word > mark")!;
  expect(paragraph.dataset.srcStart).toBe("0");
  expect(paragraph.dataset.src).toBe("0");
  expect(mark.textContent).toBe("changed");
  expect(offsetAt(mark, 0)).toBe(7);
  expect(offsetAt(mark, 1)).toBe(14);
  expectRoundTrip(paragraph, source, "after");
  expectRoundTrip(paragraph, source, "changed");
  expect(paragraph.textContent).toBe("Before changed & after");
});

it("test_returns_null_outside_source_runs", () => {
  const { container } = renderMarkdown("# Heading");
  const text = pointAt(container, 2)!.node;
  expect(offsetAt(text, 7)).toBe(9);
  expect(offsetAt(text, 8)).toBeNull();
  expect(offsetAt(container, 0)).toBeNull();
  expect(pointAt(container, 0)).toBeNull();
  expect(pointAt(container, 10)).toBeNull();
});
