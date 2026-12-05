import { useAtomValue } from "jotai";
import type { JSX } from "react";

import type { Item, Turn } from "@/plan/api/schema-chat";
import { ItemView } from "./items";
import { isSpawnTool } from "./tool-row";
import { groupToolRows, unendedTasksAtom, type ToolGroup } from "./tool-group";
import { Untrusted } from "./visible-controls";

type ToolItem = Extract<Item, { type: "tool" }>;

function nestedTools(turn: Turn): ToolItem[] {
  const parents = new Set(
    turn.items
      .filter((item): item is ToolItem => item.type === "tool" && isSpawnTool(item.name))
      .map((item) => item.tool_use_id),
  );
  return turn.items.filter(
    (item): item is ToolItem =>
      item.type === "tool" &&
      item.subagent !== null &&
      item.parent !== null &&
      parents.has(item.parent),
  );
}

function TranscriptItem({
  item,
  turn,
  nested,
}: {
  item: Item;
  turn: Turn;
  nested: ToolItem[];
}): JSX.Element {
  return (
    <div
      aria-live={item.type === "text" ? undefined : "off"}
      aria-atomic={item.type === "text" ? true : undefined}
      className={item.type === "tool" ? "chat-tool-run" : undefined}
    >
      <ItemView
        item={item}
        turn={turn}
        nested={
          item.type === "tool"
            ? nested.filter((child) => child.parent === item.tool_use_id)
            : undefined
        }
      />
    </div>
  );
}

function FoldedTools({
  group,
  turn,
  nested,
}: {
  group: ToolGroup;
  turn: Turn;
  nested: ToolItem[];
}): JSX.Element {
  return (
    <details aria-live="off" className="chat-tool-fold">
      <summary>
        <Untrusted text={group.label} />
      </summary>
      {group.items.map((item) => (
        <TranscriptItem key={item.id} item={item} turn={turn} nested={nested} />
      ))}
    </details>
  );
}

export function TurnItems({ turn }: { turn: Turn }): JSX.Element {
  const background = useAtomValue(unendedTasksAtom);
  const nested = nestedTools(turn);
  const nestedIds = new Set(nested.map((item) => item.id));
  // A pending request is drawn once, at the end of the transcript (PendingDecision). Thinking
  // markers draw nothing, so they are dropped before tool rows are grouped.
  const items = turn.items.filter(
    (item) =>
      !nestedIds.has(item.id) &&
      item.type !== "thinking" &&
      !(item.type === "permission" && item.status === "pending"),
  );
  return (
    <div className="chat-turn-items">
      {groupToolRows(items, background).map((row) =>
        "items" in row ? (
          <FoldedTools key={`tools-${row.items[0]?.id}`} group={row} turn={turn} nested={nested} />
        ) : (
          <TranscriptItem key={row.id} item={row} turn={turn} nested={nested} />
        ),
      )}
    </div>
  );
}

/** The assistant's typing bubble while the model works; the words are for screen readers. */
export function TypingBubble(): JSX.Element {
  return (
    <div className="chat-typing" aria-live="off">
      <span className="chat-typing-dot" aria-hidden="true" />
      <span className="chat-typing-dot" aria-hidden="true" />
      <span className="chat-typing-dot" aria-hidden="true" />
      <span className="sr-only">Working</span>
    </div>
  );
}
