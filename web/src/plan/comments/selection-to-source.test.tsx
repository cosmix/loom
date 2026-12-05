import { cleanup, render } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";

import { Markdown } from "@/plan/markdown";

import { selectionToSource } from "./selection-to-source";

const path = "doc/product/alpha/section_01.md";
const source = "First\r\n\r\n**🥁** and &amp; rest";

afterEach(() => {
  document.getSelection()?.removeAllRanges();
  cleanup();
});

it("test_map_rendered_selection_to_lf_utf16_source_with_markdown_syntax", () => {
  const { getByTestId } = render(
    <div data-testid="source">
      <Markdown
        source={source}
        path={path}
        sections={[]}
        onNavigate={() => {}}
        docPaths={new Set()}
        anchorsOf={() => null}
      />
    </div>,
  );
  const root = getByTestId("source");
  // A sole text run keeps its source offset on the enclosing element.
  const strong = root.querySelector("strong[data-src]")!.firstChild!;
  const rest = root.querySelector("strong + [data-src]")!.firstChild!;
  const selection = document.getSelection()!;
  const range = document.createRange();
  range.setStart(strong, 0);
  range.setEnd(rest, " and &".length);
  selection.addRange(range);

  expect(selectionToSource(root, selection, path, source)).toEqual({
    doc_path: path,
    start: 9,
    end: 23,
    quote: "🥁** and &amp;",
  });
});

it("test_map_plan_record_offsets_after_hidden_metadata", () => {
  const text = "Prose\n<!-- loom METADATA -->\n<!-- END loom METADATA -->\nRecord";
  const base = text.indexOf("Record");
  const { getByTestId } = render(
    <div data-testid="source" data-doc-container data-src-tail={base}>
      <article>
        <div className="md">
          <p>
            <span data-src={0}>Prose</span>
          </p>
        </div>
        <div className="md">
          <p>
            <span data-src={0}>Record</span>
          </p>
        </div>
      </article>
    </div>,
  );
  const root = getByTestId("source");
  const record = root.querySelectorAll("[data-src]")[1]!.firstChild!;
  const selection = document.getSelection()!;
  const range = document.createRange();
  range.setStart(record, 1);
  range.setEnd(record, 4);
  selection.addRange(range);

  expect(selectionToSource(root, selection, path, text)).toEqual({
    doc_path: path,
    start: base + 1,
    end: base + 4,
    quote: "eco",
  });
});
