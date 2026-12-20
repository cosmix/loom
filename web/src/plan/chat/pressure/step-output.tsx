import { useLayoutEffect, useRef, useState, type JSX } from "react";
import { Link } from "react-router";

import type { Item } from "@/plan/api/schema-chat";
import { toAddress } from "@/plan/files/address";
import { AssistantProse } from "../items";
import { Untrusted } from "../visible-controls";
import { FileChip } from "./file-chip";
import { useReviewExcerpt } from "./review-excerpt";

type ToolItem = Extract<Item, { type: "tool" }>;

/** How many of the open turn's latest tool rows a running step shows. */
const TAIL_ROWS = 5;

/** The bridge's summary names the verb ("Read doc/a.md"); beside the tool's name it is said once. */
function tailTarget(item: ToolItem): string {
  const lead = `${item.name} `;
  return item.summary.startsWith(lead) ? item.summary.slice(lead.length) : item.summary;
}

/**
 * What a running step is doing now: the latest tool rows of its open turn, the pending one set in
 * the accent text colour under the pending row's sweep. The rows draw no busy sign: the stop's
 * turning arrows are the step's one live sign.
 */
export function LiveTail({ tools }: { tools: ToolItem[] }): JSX.Element | null {
  const rows = tools.slice(-TAIL_ROWS);
  if (rows.length === 0) return null;
  return (
    <ul className="rail-tail" aria-label="Latest activity">
      {rows.map((item) => (
        <li key={item.id} data-status={item.status}>
          <span>
            <Untrusted text={item.name} />
          </span>
          <span>
            <Untrusted text={tailTarget(item)} />
          </span>
        </li>
      ))}
    </ul>
  );
}

/** Whether the clamped prose holds more than it shows; jsdom lays nothing out and reads false. */
function useOverflows(markdown: string, clamped: boolean) {
  const box = useRef<HTMLDivElement>(null);
  const [overflows, setOverflows] = useState(false);
  useLayoutEffect(() => {
    const node = box.current;
    if (!node || !clamped) return;
    const prose = node.querySelector(".md") ?? node;
    const measure = () => setOverflows(prose.scrollHeight > prose.clientHeight + 1);
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(measure);
    observer.observe(node);
    return () => observer.disconnect();
  }, [markdown, clamped]);
  return { box, overflows };
}

/**
 * A finished Claude step's closing reply as assistant prose. `clamp` cuts it at three lines, and
 * `more` offers the rest in place when the cut hides any; a folded round opens through its own
 * chevron instead.
 */
export function StepReply({
  markdown,
  clamp,
  more = clamp,
}: {
  markdown: string;
  clamp: boolean;
  more?: boolean;
}): JSX.Element {
  const [whole, setWhole] = useState(false);
  const clamped = clamp && !whole;
  const { box, overflows } = useOverflows(markdown, clamped);
  return (
    <>
      <div
        ref={box}
        className="rail-reply chat-assistant-text"
        data-clamp={clamped ? "" : undefined}
      >
        <AssistantProse markdown={markdown} />
      </div>
      {more && (whole || overflows) && (
        <button
          type="button"
          className="rail-link"
          aria-expanded={whole}
          onClick={() => setWhole((value) => !value)}
        >
          {whole ? "Show less" : "Show all"}
        </button>
      )}
    </>
  );
}

/** The files a step edited, each a chip with its Diff when the caller knows one. */
export function StepFiles({
  paths,
  diffOf,
}: {
  paths: string[];
  diffOf: (path: string) => string | null;
}): JSX.Element | null {
  if (paths.length === 0) return null;
  return (
    <ul className="rail-files" aria-label="Edited files">
      {paths.map((path) => (
        <li key={path}>
          <FileChip path={path} to={toAddress(path)} diffTo={diffOf(path)} />
        </li>
      ))}
    </ul>
  );
}

/**
 * A written Codex or Agy review: its first lines as a quote in the reading face, then the report. Every
 * round writes the same file, so `current` is false for a round whose review a later one replaced:
 * it keeps the quote it already read and says where the file went.
 */
export function ReviewExcerpt({
  path,
  readKey,
  current,
}: {
  path: string;
  /** Names this round's review of this run; the file is read once per key. */
  readKey: string;
  current: boolean;
}): JSX.Element {
  const excerpt = useReviewExcerpt(path, readKey, current);
  return (
    <div className="rail-out">
      {excerpt !== null && (
        <blockquote className="rail-quote">
          <Untrusted text={excerpt} />
        </blockquote>
      )}
      {current ? (
        <Link className="rail-link" to={toAddress(path)}>
          Read the review
        </Link>
      ) : (
        <p className="rail-meta">A later round's review replaced this file.</p>
      )}
    </div>
  );
}
