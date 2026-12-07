import { expect, it } from "vitest";

import fixture from "@/plan/api/fixtures/comments-feature.json";
import { commentsViewSchema, type ThreadView } from "@/plan/api/schema-comments";

import { groupThreads, otherQuotes } from "./thread-groups";

const {
  threads: [base],
} = commentsViewSchema.parse(fixture);
const S1 = "doc/product/alpha/section_01.md";
const S2 = "doc/product/alpha/section_02.md";

function thread(id: string, doc: string, quote: string | null, start = 0, day = 1): ThreadView {
  return {
    ...base,
    id,
    doc_path: doc,
    kind: quote === null ? "document" : "passage",
    placement: quote === null ? "document" : "anchored",
    summary_quote: null,
    created_at: `2026-11-${String(day).padStart(2, "0")}T10:00:00Z`,
    anchors:
      quote === null
        ? []
        : [
            {
              doc_key: `path:${doc}`,
              doc_path: doc,
              quote,
              start,
              end: start + 1,
              placement: "anchored",
            },
          ],
  };
}

it("test_group_threads_by_document_then_passage_in_reading_order", () => {
  const groups = groupThreads([
    thread("late-passage", S1, "Second passage", 40, 1),
    thread("reply-later", S1, "First passage", 5, 3),
    thread("other-doc", S2, "Elsewhere", 0, 1),
    thread("whole", S1, null, 0, 2),
    thread("first", S1, "First passage", 5, 2),
  ]);
  expect(groups.map((group) => group.path)).toEqual([S1, S2]);
  const passages = groups[0]!.passages;
  // The whole-document group leads, then passages by position; a passage's threads oldest first.
  expect(passages.map((passage) => passage.quote)).toEqual([
    null,
    "First passage",
    "Second passage",
  ]);
  expect(passages[1]!.threads.map((t) => t.id)).toEqual(["first", "reply-later"]);
});

it("test_group_threads_on_a_path_files_them_under_their_passage_there", () => {
  // The fixture thread quotes one passage in section_01 and two in section_02.
  const [group] = groupThreads([base], S2);
  expect(group!.path).toBe(S2);
  expect(group!.passages.map((passage) => passage.quote)).toEqual(["A second passage"]);
  expect(otherQuotes(base, "A second passage", S2)).toEqual([
    "Both sections describe the change.",
    "A third passage",
  ]);
});

it("test_group_threads_without_a_passage_on_the_path_files_them_under_the_whole_document", () => {
  const elsewhere = thread("elsewhere", S2, "Only in the other document", 7);
  const here = thread("here", S1, "A passage here", 3);
  const [group] = groupThreads([elsewhere, here], S1);
  expect(group!.passages.map((passage) => passage.quote)).toEqual([null, "A passage here"]);
  expect(group!.passages[0]!.key).toBe("document");
  expect(group!.passages[0]!.threads.map((t) => t.id)).toEqual(["elsewhere"]);
});
