import type { Code, List, ListItem, Paragraph, PhrasingContent, RootContent } from "mdast";
import { Fragment, type FragmentInstance, type JSX, type ReactNode } from "react";

import { visibleBidi } from "@/lib/visible-bidi";
import { CodeBlock } from "@/plan/markdown/code-block";
import { rawHtmlText, type RenderContext } from "@/plan/markdown/context";
import { coversValue } from "@/plan/markdown/covers";
import { CoversBlock } from "@/plan/markdown/covers-block";
import { Heading } from "@/plan/markdown/heading";
import { inlineContent, renderInlines } from "@/plan/markdown/inline";
import { MarkdownTable } from "@/plan/markdown/table";

type Positioned = Pick<RootContent, "position">;

function sourceRange(node: Positioned) {
  return {
    "data-src-start": node.position?.start.offset,
    "data-src-end": node.position?.end.offset,
  };
}

type ElementObserver = {
  observe(element: Element): void;
  unobserve(element: Element): void;
};

// The installed React runtime exposes fragment observation before its TypeScript declarations.
interface BlockFragment extends FragmentInstance {
  observeUsing(observer: ElementObserver): void;
  unobserveUsing(observer: ElementObserver): void;
}

/** Some block components own their DOM elements. A fragment ref reaches those without a wrapper. */
function renderedRange(node: Positioned, children: ReactNode, selector?: string): ReactNode {
  const start = node.position?.start.offset;
  const end = node.position?.end.offset;
  if (start === undefined || end === undefined) return children;
  const target = (element: Element) =>
    selector ? (element.querySelector(selector) ?? element) : element;
  return (
    <Fragment
      ref={(instance) => {
        if (!instance) return;
        const fragment = instance as BlockFragment;
        const observer: ElementObserver = {
          observe(element) {
            const block = target(element);
            block.setAttribute("data-src-start", String(start));
            block.setAttribute("data-src-end", String(end));
          },
          unobserve(element) {
            const block = target(element);
            block.removeAttribute("data-src-start");
            block.removeAttribute("data-src-end");
          },
        };
        fragment.observeUsing(observer);
        return () => fragment.unobserveUsing(observer);
      }}
    >
      {children}
    </Fragment>
  );
}

function headingAnchor(line: number | undefined, context: RenderContext): string | null {
  if (!context.headingIds || line === undefined) return null;
  return context.headingAnchor(line);
}

/**
 * A suppressed title still leaves its server anchor behind, so links and scroll
 * restore to it find an (empty, zero-size) target.
 */
function SuppressedAnchor({ anchor }: { anchor: string | null }): JSX.Element | null {
  return anchor === null ? null : <span id={anchor} />;
}

function ListItemView(props: {
  item: ListItem;
  tight: boolean;
  context: RenderContext;
}): JSX.Element {
  const { item, tight, context } = props;
  const task = item.checked === true || item.checked === false;
  return (
    <li className={task ? "md-task" : undefined} {...sourceRange(item)}>
      {task && <input type="checkbox" checked={item.checked === true} disabled readOnly />}
      {renderBlockNodes(item.children, context, tight)}
    </li>
  );
}

function ListView({ node, context }: { node: List; context: RenderContext }): JSX.Element {
  // A list is loose (its paragraphs keep their <p>) when any item is spread.
  const tight = !(node.spread || node.children.some((item) => item.spread));
  const items = node.children.map((item, index) => (
    <ListItemView key={index} item={item} tight={tight} context={context} />
  ));
  if (node.ordered) {
    return (
      <ol start={node.start ?? undefined} {...sourceRange(node)}>
        {items}
      </ol>
    );
  }
  return (
    <ul
      className={node.children.some((item) => item.checked != null) ? "md-tasks" : undefined}
      {...sourceRange(node)}
    >
      {items}
    </ul>
  );
}

function renderParagraph(node: Paragraph, context: RenderContext, tight: boolean): ReactNode {
  const covers = context.covers ?? null;
  const value = covers === null ? null : coversValue(node, covers.source);
  if (covers !== null && value !== null) {
    return renderedRange(node, <CoversBlock value={value} covers={covers} context={context} />);
  }
  if (tight) return renderInlines(node.children, context);
  return <p {...sourceRange(node)} {...inlineContent(node.children, context)} />;
}

function renderHeading(node: Extract<RootContent, { type: "heading" }>, context: RenderContext) {
  return renderedRange(
    node,
    <Heading
      depth={node.depth}
      anchor={headingAnchor(node.position?.start.line, context)}
      path={context.path}
    >
      {renderInlines(node.children, context)}
    </Heading>,
    `h${node.depth}`,
  );
}

function renderCode(node: Code, context: RenderContext): ReactNode {
  const code = (
    <CodeBlock value={node.value} lang={node.lang ?? null} sourceRun={context.sourceRun?.(node)} />
  );
  return renderedRange(node, code, "pre");
}

function renderBlock(node: RootContent, context: RenderContext, tight: boolean): ReactNode {
  switch (node.type) {
    case "paragraph":
      return renderParagraph(node, context, tight);
    case "heading":
      return renderHeading(node, context);
    case "thematicBreak":
      return <hr {...sourceRange(node)} />;
    case "blockquote":
      return (
        <blockquote {...sourceRange(node)}>{renderBlockNodes(node.children, context)}</blockquote>
      );
    case "list":
      return <ListView node={node} context={context} />;
    case "listItem":
      return <ListItemView item={node} tight={tight} context={context} />;
    case "code":
      return renderCode(node, context);
    case "html": {
      const text = rawHtmlText(visibleBidi(node.value));
      return text ? (
        <p className="md-raw" {...sourceRange(node)}>
          {text}
        </p>
      ) : null;
    }
    case "table":
      return renderedRange(node, <MarkdownTable node={node} context={context} />, "table");
    case "footnoteDefinition":
      return (
        <div className="md-footnote" {...sourceRange(node)}>
          <span className="md-footnote-label">[{visibleBidi(node.label ?? node.identifier)}]</span>
          {renderBlockNodes(node.children, context)}
        </div>
      );
    case "definition":
    case "tableRow":
    case "tableCell":
    case "yaml":
      return null;
    default:
      return renderInlines([node], context);
  }
}

function renderBlockNodes(
  nodes: readonly RootContent[],
  context: RenderContext,
  tight = false,
  suppressedIndex = -1,
): ReactNode[] {
  return nodes.map((node, index) => (
    <Fragment key={index}>
      {index === suppressedIndex ? (
        <SuppressedAnchor anchor={headingAnchor(node.position?.start.line, context)} />
      ) : (
        renderBlock(node, context, tight)
      )}
    </Fragment>
  ));
}

function headingText(nodes: readonly PhrasingContent[]): string {
  return nodes
    .map((node) => {
      if (node.type === "text" || node.type === "inlineCode") return node.value;
      if ("children" in node) return headingText(node.children);
      if (node.type === "break") return " ";
      if (node.type === "image" || node.type === "imageReference") return node.alt ?? "";
      return "";
    })
    .join("");
}

/** `headingText` yields a code span's value without its backticks, so a title compared with it drops them too. */
export function normalizeTitle(title: string): string {
  return title.replaceAll("`", "").trim().replace(/\s+/g, " ");
}

/** Renders mdast nodes to React elements; `tight` drops the <p> of a tight list's paragraphs. */
export function renderBlocks(
  nodes: readonly RootContent[],
  context: RenderContext,
  tight = false,
): ReactNode[] {
  const title = normalizeTitle(context.suppressTitle ?? "");
  const firstH1 = nodes.findIndex((node) => node.type === "heading" && node.depth === 1);
  const heading = nodes[firstH1];
  const suppressedIndex =
    title && heading?.type === "heading" && normalizeTitle(headingText(heading.children)) === title
      ? firstH1
      : -1;
  // Nested blocks bypass this entry point so their headings always remain visible.
  return renderBlockNodes(nodes, context, tight, suppressedIndex);
}
