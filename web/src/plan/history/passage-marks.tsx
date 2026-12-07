import { Ellipsis } from "lucide-react";
import { DropdownMenu } from "radix-ui";
import {
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type RefObject,
} from "react";
import { createPortal } from "react-dom";

import { Untrusted } from "@/plan/chat/visible-controls";
import type { DiffBlock } from "@/plan/diff/block-diff";
import { CLAUDE_COLOUR } from "@/plan/live/hue";
import { personColour } from "@/plan/live/presence-atoms";

import type { AuthorView, Passage } from "./api";
import { passagesByBlock } from "./passage-blocks";

import "./history.css";

interface Props {
  root: RefObject<HTMLDivElement | null>;
  blocks: DiffBlock[];
  before: string;
  after: string;
  passages: Passage[];
  contributors: AuthorView[];
  feature: string;
  onRevert?: (passage: Passage, opener: HTMLElement | null) => void;
}

function credit(author: AuthorView, feature: string) {
  switch (author.kind) {
    case "person":
      return { name: author.name, colour: personColour(feature, author.id) };
    case "claude":
      return { name: "Claude", colour: CLAUDE_COLOUR };
    case "suggestion":
      return {
        name: `Suggested by ${author.suggester.name}, accepted by ${author.accepted_by.name}`,
        colour: personColour(feature, author.suggester.id),
      };
    case "repository":
      return { name: author.name ?? "Repository", colour: "var(--muted-foreground)" };
  }
}

function Attribution({ name, colour }: ReturnType<typeof credit>) {
  const id = useId();
  const [hovered, setHovered] = useState(false);
  const [focused, setFocused] = useState(false);
  const [pinned, setPinned] = useState(false);
  const hide = () => {
    setHovered(false);
    setFocused(false);
    setPinned(false);
  };
  return (
    <span
      className="history-attribution"
      onPointerEnter={() => setHovered(true)}
      onPointerLeave={() => setHovered(false)}
    >
      <button
        type="button"
        className="history-attribution-mark"
        aria-label="Change attribution"
        aria-describedby={id}
        style={{ "--history-author-colour": colour } as CSSProperties}
        onFocus={() => setFocused(true)}
        onBlur={hide}
        onClick={() => {
          setFocused(false);
          setPinned(!pinned);
        }}
        onKeyDown={(event) => {
          if (event.key === "Escape" && (hovered || focused || pinned)) {
            event.stopPropagation();
            hide();
          }
        }}
      >
        <span aria-hidden="true">●</span>
      </button>
      <span
        className="history-attribution-tooltip"
        id={id}
        role="tooltip"
        hidden={!(hovered || focused || pinned)}
      >
        <Untrusted text={name} />
      </span>
    </span>
  );
}

function RevertMenu({
  passages,
  onRevert,
}: {
  passages: Passage[];
  onRevert: NonNullable<Props["onRevert"]>;
}) {
  const trigger = useRef<HTMLButtonElement>(null);
  const restoring = useRef(false);
  return (
    <DropdownMenu.Root modal={false}>
      <DropdownMenu.Trigger ref={trigger} className="history-block-menu" aria-label="Block actions">
        <Ellipsis size={16} aria-hidden="true" />
      </DropdownMenu.Trigger>
      <DropdownMenu.Portal>
        <DropdownMenu.Content
          className="history-block-choices"
          align="start"
          sideOffset={4}
          onCloseAutoFocus={(event) => {
            if (restoring.current) event.preventDefault();
            restoring.current = false;
          }}
        >
          {passages.map((passage, index) => (
            <DropdownMenu.Item
              key={index}
              onSelect={() => {
                restoring.current = true;
                onRevert(passage, trigger.current);
              }}
            >
              {passages.length === 1
                ? "Revert this block"
                : `Revert this block · change ${index + 1}`}
            </DropdownMenu.Item>
          ))}
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  );
}

function BlockMarks({
  passages,
  contributors,
  feature,
  onRevert,
}: Omit<Props, "root" | "blocks" | "before" | "after">) {
  const credits = new Map<string, ReturnType<typeof credit>>();
  for (const passage of passages) {
    const deleted = passage.after[0] === passage.after[1];
    const author =
      passage.git_author && (!passage.author || passage.author.kind === "repository")
        ? { kind: "repository" as const, name: passage.git_author }
        : passage.author;
    const authors = deleted ? contributors : author ? [author] : [];
    for (const author of authors) {
      const mark = credit(author, feature);
      if (deleted) mark.name = `Removed · ${mark.name}`;
      credits.set(JSON.stringify(mark), mark);
    }
    if (deleted && !authors.length)
      credits.set("Removed", { name: "Removed", colour: "var(--diff-del)" });
  }
  return (
    <div className="history-block-marks">
      {[...credits].map(([key, mark]) => (
        <Attribution key={key} {...mark} />
      ))}
      {onRevert && <RevertMenu passages={passages} onRevert={onRevert} />}
    </div>
  );
}

export function PassageMarks({ root, blocks, before, after, passages, ...props }: Props) {
  const entries = useMemo(
    () => passagesByBlock(blocks, passages, before, after),
    [blocks, passages, before, after],
  );
  const [hosts, setHosts] = useState<HTMLElement[]>([]);
  useEffect(() => {
    // RenderedDiff exposes its block elements. Changed blocks are never folded.
    setHosts(
      Array.from(
        root.current?.querySelectorAll<HTMLElement>(
          '.diff-rendered > [data-diff-block]:not([data-diff-block="same"])',
        ) ?? [],
      ),
    );
  }, [root, entries]);
  return hosts.map((host, index) => {
    const entry = entries[index];
    return entry?.passages.length
      ? createPortal(<BlockMarks passages={entry.passages} {...props} />, host, String(index))
      : null;
  });
}
