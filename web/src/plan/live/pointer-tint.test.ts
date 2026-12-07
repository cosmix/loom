import { afterEach, expect, it, vi } from "vitest";

import { textsBackward, textsOf } from "./pointer-tint";

const PARAGRAPHS = 3000;

afterEach(() => {
  document.body.replaceChildren();
  vi.restoreAllMocks();
});

/** `count` paragraphs, each holding the text `p<index>`, in one container. */
function page(count = PARAGRAPHS): { box: HTMLElement; text: (index: number) => Text } {
  const box = document.createElement("div");
  for (let index = 0; index < count; index++) {
    const paragraph = document.createElement("p");
    paragraph.textContent = `p${index}`;
    box.append(paragraph);
  }
  document.body.append(box);
  return { box, text: (index) => box.children[index]!.firstChild as Text };
}

const values = (texts: Iterable<Text>) => [...texts].map((text) => text.data);

it("test_texts_of_a_range_are_the_texts_it_covers_in_both_directions", () => {
  const { box, text } = page(10);
  const range = document.createRange();
  range.setStart(text(2), 1);
  range.setEnd(text(5), 1);
  expect(values(textsOf(range))).toEqual(["p2", "p3", "p4", "p5"]);
  expect(values(textsBackward(range))).toEqual(["p5", "p4", "p3", "p2"]);
  range.setStart(box, 3);
  range.setEnd(box, 6);
  expect(values(textsOf(range))).toEqual(["p3", "p4", "p5"]);
  expect(values(textsBackward(range))).toEqual(["p5", "p4", "p3"]);
  range.selectNodeContents(box);
  expect(values(textsOf(range, (node) => node.data.endsWith("9")))).toEqual(["p9"]);
  expect(values(textsBackward(range, (node) => node.data.endsWith("0")))).toEqual(["p0"]);
});

it("test_a_range_late_in_a_large_page_does_not_visit_the_text_before_it", () => {
  const { box, text } = page();
  const intersects = vi.spyOn(Range.prototype, "intersectsNode");
  const range = document.createRange();
  range.setStart(text(PARAGRAPHS - 3), 0);
  range.setEnd(box, PARAGRAPHS);
  expect(values(textsOf(range))).toEqual(["p2997", "p2998", "p2999"]);
  expect(intersects.mock.calls.length).toBeLessThan(10);
});

it("test_a_whole_page_selection_finds_its_last_text_without_walking_the_page", () => {
  const { box } = page();
  const intersects = vi.spyOn(Range.prototype, "intersectsNode");
  const range = document.createRange();
  range.selectNodeContents(box);
  expect(values(textsBackward(range, undefined, 1))).toEqual(["p2999"]);
  expect(intersects.mock.calls.length).toBeLessThan(10);
});

it("test_the_limit_counts_every_text_visited_not_only_those_accepted", () => {
  const { box } = page(100);
  const range = document.createRange();
  range.selectNodeContents(box);
  expect(values(textsOf(range, (node) => node.data === "p90", 50))).toEqual([]);
  expect(values(textsBackward(range, (node) => node.data === "p10", 50))).toEqual([]);
  expect(values(textsOf(range, (node) => node.data === "p10", 50))).toEqual(["p10"]);
});
