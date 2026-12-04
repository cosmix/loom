import type { InlineCode, PhrasingContent, Text } from "mdast";
import { Fragment, type JSX, type MouseEvent, type ReactNode } from "react";

import { visibleBidi } from "@/lib/visible-bidi";
import { visibleControls } from "@/plan/chat/visible-controls";
import { repoRel, resolveLink, toAddress } from "@/plan/files/address";
import { rawHtmlText, type RenderContext } from "@/plan/markdown/context";

/** A plain left click; a modified or middle click keeps the browser's own behaviour. */
function isPlainClick(event: MouseEvent<HTMLAnchorElement>): boolean {
  return (
    !event.defaultPrevented &&
    event.button === 0 &&
    !event.metaKey &&
    !event.ctrlKey &&
    !event.shiftKey &&
    !event.altKey
  );
}

function missingProps(missing: boolean): { className?: string; title?: string } {
  return missing ? { className: "md-missing", title: "not found" } : {};
}

/** A link to a document of the tree, followed in the app; a path or anchor it lacks is marked. */
export function DocLink(props: {
  path: string;
  anchor: string | null;
  context: RenderContext;
  children: ReactNode;
}): JSX.Element {
  const { path, anchor, context } = props;
  const address = toAddress(path, anchor);
  const missing =
    !context.docPaths.has(path) ||
    (anchor !== null && context.anchorsOf(path)?.has(anchor) === false);
  const follow = (event: MouseEvent<HTMLAnchorElement>) => {
    if (!isPlainClick(event)) return;
    event.preventDefault();
    context.onNavigate(address);
  };
  return (
    <a href={address} onClick={follow} {...missingProps(missing)}>
      {props.children}
    </a>
  );
}

/**
 * A `#anchor` link scrolls to the heading in the same rendered document. When
 * that document is not on screen with ids (an excerpt, chat text), it opens
 * the document at the anchor instead.
 */
function AnchorLink(props: {
  anchor: string;
  context: RenderContext;
  children: ReactNode;
}): JSX.Element {
  const { anchor, context } = props;
  const address = toAddress(context.path, anchor);
  const missing = context.anchorsOf(context.path)?.has(anchor) === false;
  const follow = (event: MouseEvent<HTMLAnchorElement>) => {
    if (!isPlainClick(event)) return;
    event.preventDefault();
    const scope = event.currentTarget.closest(".md");
    const target = Array.from(scope?.querySelectorAll("[id]") ?? []).find(
      (element) => element.id === anchor,
    );
    if (target) target.scrollIntoView({ block: "start" });
    else context.onNavigate(address);
  };
  return (
    <a href={address} onClick={follow} {...missingProps(missing)}>
      {props.children}
    </a>
  );
}

/** Every link, autolink and image target goes through `resolveLink`; nothing else builds an href. */
export function SafeLink(props: {
  url: string;
  context: RenderContext;
  children: ReactNode;
}): JSX.Element {
  const { context, children } = props;
  const link = resolveLink(context.path, props.url);
  switch (link.kind) {
    case "doc":
      return (
        <DocLink path={link.path} anchor={link.anchor} context={context}>
          {children}
        </DocLink>
      );
    case "anchor":
      return (
        <AnchorLink anchor={link.anchor} context={context}>
          {children}
        </AnchorLink>
      );
    case "external":
      return (
        <a href={link.href} target="_blank" rel="noopener noreferrer">
          {children}
        </a>
      );
    case "outside":
      return (
        <span className="md-outside" title={link.target}>
          {children}
        </span>
      );
    case "text":
      return <>{children}</>;
  }
}

function markText(value: string, pattern: RegExp | null): ReactNode {
  if (pattern === null) return value;
  const parts: ReactNode[] = [];
  let last = 0;
  for (const match of value.matchAll(pattern)) {
    const start = match.index;
    if (start > last) parts.push(value.slice(last, start));
    parts.push(<mark key={start}>{match[0]}</mark>);
    last = start + match[0].length;
  }
  if (parts.length === 0) return value;
  if (last < value.length) parts.push(value.slice(last));
  return parts;
}

/**
 * A text node with its diff words in `diff-word` spans, search marks applied inside each piece.
 * Only text nodes carry diff words: inline code and code blocks stay whole.
 */
function wordText(node: Text, context: RenderContext): ReactNode {
  const offset = node.position?.start.offset;
  const ranges = offset === undefined ? undefined : context.wordMarks?.get(offset);
  const piece = (from: number, to: number) =>
    markText(visibleBidi(node.value.slice(from, to)), context.marks);
  if (ranges === undefined || ranges.length === 0) return piece(0, node.value.length);
  const parts: ReactNode[] = [];
  let last = 0;
  for (const [start, end] of ranges) {
    parts.push(
      <Fragment key={`gap${start}`}>{piece(last, start)}</Fragment>,
      <span key={start} className="diff-word">
        {piece(start, end)}
      </span>,
    );
    last = end;
  }
  parts.push(<Fragment key="rest">{piece(last, node.value.length)}</Fragment>);
  return parts;
}

/** Inline code that is exactly a document's path links to that document. */
function CodeSpan({ node, context }: { node: InlineCode; context: RenderContext }): JSX.Element {
  const { value } = node;
  const target = repoRel(value);
  const code = <code {...context.sourceRun?.(node)}>{visibleBidi(value)}</code>;
  if (!context.docPaths.has(target)) return code;
  return (
    <DocLink path={target} anchor={null} context={context}>
      {code}
    </DocLink>
  );
}

function referenceUrl(identifier: string, context: RenderContext): string | null {
  return context.definitions.get(identifier)?.url ?? null;
}

/** `insideLink`: the nodes are a link's children, where an image is plain text (an `<a>` cannot nest). */
function renderInline(
  node: PhrasingContent,
  context: RenderContext,
  insideLink: boolean,
): ReactNode {
  switch (node.type) {
    case "text": {
      const source = context.sourceRun?.(node);
      const text = wordText(node, context);
      return source ? (
        <span data-src={source["data-src"]} data-src-map={source["data-src-map"]}>
          {text}
        </span>
      ) : (
        text
      );
    }
    case "emphasis":
    case "strong":
    case "delete": {
      const Tag = node.type === "emphasis" ? "em" : node.type === "strong" ? "strong" : "del";
      return <Tag {...inlineContent(node.children, context, insideLink)} />;
    }
    case "inlineCode":
      return <CodeSpan node={node} context={context} />;
    case "break":
      return <br />;
    case "html":
      return rawHtmlText(visibleBidi(node.value));
    case "footnoteReference":
      return <sup className="md-footnote-ref">[{visibleBidi(node.label ?? node.identifier)}]</sup>;
    case "link":
      return (
        <SafeLink url={node.url} context={context}>
          {renderInlines(node.children, context, true)}
        </SafeLink>
      );
    case "image":
      // Never an <img>: the app loads nothing a document points at.
      if (insideLink) return visibleBidi(node.alt || node.url);
      return (
        <SafeLink url={node.url} context={context}>
          {visibleBidi(node.alt || node.url)}
        </SafeLink>
      );
    case "linkReference":
    case "imageReference":
      return renderReference(node, context, insideLink);
  }
}

/** A sole text run can use the enclosing element and keep its existing text children. */
export function inlineContent(
  nodes: readonly PhrasingContent[],
  context: RenderContext,
  insideLink = false,
) {
  const first = nodes[0];
  if (nodes.length === 1 && first?.type === "text") {
    return { ...context.sourceRun?.(first), children: wordText(first, context) };
  }
  return { children: renderInlines(nodes, context, insideLink) };
}

function renderReference(
  node: Extract<PhrasingContent, { type: "linkReference" | "imageReference" }>,
  context: RenderContext,
  insideLink: boolean,
): ReactNode {
  const label =
    node.type === "linkReference"
      ? renderInlines(node.children, context, true)
      : visibleBidi(node.alt || node.label || node.identifier);
  const url = referenceUrl(node.identifier, context);
  if (url === null || (insideLink && node.type === "imageReference")) return label;
  return (
    <SafeLink url={url} context={context}>
      {label}
    </SafeLink>
  );
}

export function renderInlines(
  nodes: readonly PhrasingContent[],
  context: RenderContext,
  insideLink = false,
): ReactNode[] {
  return nodes.map((node, index) => (
    <Fragment key={index}>{renderInline(node, context, insideLink)}</Fragment>
  ));
}

/**
 * Summary citations own navigation, so inline Markdown never creates a link here. Format
 * characters are made visible after the parse, so a character reference such as `&#x202E;`
 * (decoded by the parser) cannot reach the DOM as a live bidi override, and a raw one cannot
 * break delimiter flanking before the parse.
 */
function renderSummaryInline(node: PhrasingContent): ReactNode {
  const fallbackText = "value" in node ? visibleControls(node.value) : "";
  switch (node.type) {
    case "text":
      return visibleControls(node.value);
    case "inlineCode":
      return <code>{visibleControls(node.value)}</code>;
    case "emphasis":
      return <em>{renderSummaryInlines(node.children)}</em>;
    case "strong":
      return <strong>{renderSummaryInlines(node.children)}</strong>;
    case "link":
    case "linkReference":
    case "delete":
      return renderSummaryInlines(node.children);
    case "image":
    case "imageReference":
      return visibleControls(node.alt ?? "");
    case "break":
      return " ";
    case "html":
      return rawHtmlText(visibleControls(node.value));
    case "footnoteReference":
      return visibleControls(node.label ?? node.identifier);
    default:
      return fallbackText;
  }
}

export function renderSummaryInlines(nodes: readonly PhrasingContent[]): ReactNode[] {
  return nodes.map((node, index) => <Fragment key={index}>{renderSummaryInline(node)}</Fragment>);
}
