import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { within } from "@testing-library/react";
import { expect, it, vi } from "vitest";

import { commentMarks, commentSource, setCommentMarks, watchCommentEditor } from "./marks-gutter";

function ranges(state: EditorState) {
  const found: [number, number, string][] = [];
  state.field(commentMarks).between(0, state.doc.length, (from, to, mark) => {
    found.push([from, to, mark.spec.id]);
  });
  return found;
}

it("test_map_utf16_comment_mark_through_local_edits_and_replace_it_on_push", () => {
  const initial = EditorState.create({ doc: "A 🥁 passage", extensions: [commentMarks] });
  const marked = initial.update({
    effects: setCommentMarks.of([{ id: "thread", from: 2, to: 4, quote: "🥁" }]),
  }).state;
  expect(ranges(marked)).toEqual([[2, 4, "thread"]]);

  const inserted = marked.update({ changes: { from: 2, insert: "new " } }).state;
  expect(ranges(inserted)).toEqual([[6, 8, "thread"]]);
  const deleted = inserted.update({ changes: { from: 6, to: 8 } }).state;
  expect(ranges(deleted)).toEqual([]);

  const refreshed = deleted.update({
    effects: setCommentMarks.of([{ id: "thread", from: 7, to: 14, quote: "🥁" }]),
  }).state;
  expect(ranges(refreshed)).toEqual([[7, 14, "thread"]]);
});

it("test_drop_comment_ranges_outside_the_live_document", () => {
  const initial = EditorState.create({ doc: "abc", extensions: [commentMarks] });
  const pushed = initial.update({
    effects: setCommentMarks.of([
      { id: "past-end", from: 2, to: 4, quote: "" },
      { id: "empty", from: 1, to: 1, quote: "" },
      { id: "valid", from: 1, to: 2, quote: "b" },
    ]),
  }).state;
  expect(ranges(pushed)).toEqual([[1, 2, "valid"]]);
});

it("test_mount_comment_gutter_buttons_in_an_editor_created_after_the_margin", async () => {
  const root = document.createElement("div");
  document.body.append(root);
  const path = "product/alpha/section_01.md";
  const open = vi.fn();
  const comments = watchCommentEditor(root, path, open);
  comments.setRanges([{ id: "thread", from: 2, to: 4, quote: "🥁" }]);
  const view = new EditorView({
    parent: root,
    state: EditorState.create({ doc: "A 🥁 passage", extensions: [commentSource(path)] }),
  });
  try {
    const marker = await within(root).findByRole("button", { name: "Open comment thread · 🥁" });
    marker.focus();
    expect(document.activeElement).toBe(marker);
    marker.click();
    expect(open).toHaveBeenCalledWith("thread", marker);
    expect(view.dom.querySelector(".cm-comment-passage")?.textContent).toBe("🥁");
    view.dispatch({ changes: { from: 0, insert: "First: " } });
    expect(comments.readPassage("thread")).toBe("🥁");
  } finally {
    comments.close();
    view.destroy();
    root.remove();
  }
});
