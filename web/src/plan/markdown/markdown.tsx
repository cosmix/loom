import type { Root } from "mdast";
import { fromMarkdown } from "mdast-util-from-markdown";
import { gfmFromMarkdown } from "mdast-util-gfm";
import { gfm } from "micromark-extension-gfm";
import { type JSX, useMemo } from "react";

import type { SectionView } from "@/plan/api/schema-files";
import type { WordMarks } from "@/plan/diff/word-diff";
import { sourceRuns } from "@/plan/live/source-map";
import {
  collectDefinitions,
  headingAnchorLookup,
  markPattern,
  type RenderContext,
} from "@/plan/markdown/context";
import type { CoverLookup } from "@/plan/markdown/covers";
import { renderBlocks } from "@/plan/markdown/render";

import "@/plan/markdown/markdown.css";

export type MarkdownProps = {
  source: string;
  /** Repo-relative path (`doc/...`) the source belongs to; relative links resolve from it. */
  path: string;
  /** The document's sections; headings take the anchor of the section starting on their line. */
  sections: SectionView[];
  /** Called with a file-mode address when a document link is followed. */
  onNavigate: (address: string) => void;
  /** Case-insensitive whole terms to highlight in text. */
  marks?: string[];
  /** Repo-relative paths of every document file mode can open. */
  docPaths: ReadonlySet<string>;
  /** Anchors of a document, or null when they are not known. */
  anchorsOf: (path: string) => ReadonlySet<string> | null;
  /** File lines before the first line of `source`, for an excerpt. Default 0. */
  lineOffset?: number;
  /** When false, headings carry no id and no copy control. Default true. */
  headingIds?: boolean;
  /** Hide the first top-level H1 when its plain text matches this document title. */
  suppressTitle?: string | null;
  /** Spec sections by number; when set, `Covers:` lines are drawn as the headings they name. */
  covers?: CoverLookup | null;
  /** Changed words of a rendered diff side, by text node start offset in `source`. */
  wordMarks?: WordMarks;
};

export function parseMarkdown(source: string, runs?: ReturnType<typeof sourceRuns>): Root {
  const gfmExtensions = gfmFromMarkdown();
  const mdastExtensions = runs ? [runs.capture, ...gfmExtensions, runs.reconcile] : gfmExtensions;
  return fromMarkdown(source, { extensions: [gfm()], mdastExtensions });
}

/**
 * Renders untrusted Markdown to React elements. Raw HTML is shown as text,
 * links pass the file-mode link rules, images become links, and no element is
 * ever built from an HTML string.
 */
export function Markdown({
  source,
  path,
  sections,
  onNavigate,
  marks,
  docPaths,
  anchorsOf,
  lineOffset = 0,
  headingIds = true,
  suppressTitle,
  covers = null,
  wordMarks,
}: MarkdownProps): JSX.Element {
  const { root, sourceRun } = useMemo(() => {
    const runs = sourceRuns();
    return {
      root: parseMarkdown(source, runs),
      sourceRun: runs.attributes,
    };
  }, [source]);
  const definitions = useMemo(() => collectDefinitions(root), [root]);
  const headingAnchor = useMemo(
    () => headingAnchorLookup(sections, lineOffset),
    [sections, lineOffset],
  );
  const marked = useMemo(() => markPattern(marks), [marks]);
  const context: RenderContext = {
    path,
    onNavigate,
    docPaths,
    anchorsOf,
    headingAnchor,
    headingIds,
    suppressTitle,
    marks: marked,
    wordMarks,
    sourceRun,
    definitions,
    covers: covers === null ? null : { lookup: covers, source },
  };
  return <div className="md">{renderBlocks(root.children, context)}</div>;
}
