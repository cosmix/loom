import { AtSign, BellRing, ClipboardCheck, MessageSquare, Shield } from "lucide-react";
import { useRef, type MouseEvent } from "react";

import { Button } from "@/components/ui/button";
import type { InboxItemView } from "@/plan/api/schema-inbox";
import { Untrusted } from "@/plan/chat/visible-controls";
import { PersonAvatar } from "@/plan/members/level-row";

import { itemHref } from "./item-href";

/** Each item kind's label and glyph; the empty state's legend draws the same glyphs. */
export const kinds = {
  mention: { label: "Mention", plural: "mentions", glyph: AtSign },
  reply: { label: "Reply", plural: "replies", glyph: MessageSquare },
  review_request: { label: "Review request", plural: "review requests", glyph: ClipboardCheck },
  review_answer: { label: "Review answer", plural: "review answers", glyph: ClipboardCheck },
  unrequested_answer: {
    label: "Unrequested review answer",
    plural: "unrequested review answers",
    glyph: ClipboardCheck,
  },
  role_change: { label: "Role change", plural: "role changes", glyph: Shield },
  level_change: { label: "Level change", plural: "level changes", glyph: Shield },
  prompt: { label: "Prompt", plural: "prompts", glyph: BellRing },
} satisfies Record<InboxItemView["kind"], { label: string; plural: string; glyph: typeof AtSign }>;

function closedState({ waiting, waiting_name }: InboxItemView) {
  switch (waiting?.kind) {
    case "answered":
      return "Answered";
    case "withdrawn":
      return "Withdrawn";
    case "answered_by":
      return `Answered by ${waiting_name ?? waiting.person}`;
    case "turn_stopped":
      return `Turn stopped by ${waiting_name ?? waiting.person}`;
    case "turn_ended":
      return "Turn ended";
    default:
      return null;
  }
}

function ItemActor({ item }: { item: InboxItemView }) {
  if (item.actor === null) return item.kind === "prompt" ? <span>Claude</span> : null;
  return (
    <span className="inline-flex items-center gap-1">
      {item.actor_view && <PersonAvatar key={item.actor_view.avatar} person={item.actor_view} />}
      <Untrusted text={item.actor_view?.display_name ?? item.actor} />
    </span>
  );
}

const timeFormat = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });

function ItemTime({ at }: { at: string }) {
  const ms = Date.parse(at);
  return <time dateTime={at}>{Number.isFinite(ms) ? timeFormat.format(ms) : at}</time>;
}

export function InboxItem({
  item,
  busy,
  onOpen,
  onMarkUnread,
}: {
  item: InboxItemView;
  busy: boolean;
  onOpen: (event: MouseEvent<HTMLAnchorElement>, item: InboxItemView) => void;
  onMarkUnread: (key: string) => void;
}) {
  const link = useRef<HTMLAnchorElement>(null);
  const { label, plural, glyph: Glyph } = kinds[item.kind];
  const closed = closedState(item);
  return (
    <li className="py-1">
      <a
        ref={link}
        href={itemHref(item)}
        onClick={(event) => onOpen(event, item)}
        onAuxClick={(event) => {
          if (event.button === 1) onOpen(event, item);
        }}
        className="block rounded-md px-2 py-2 wrap-anywhere hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
      >
        <span className="flex items-center gap-2 font-medium">
          <Glyph className="size-4 shrink-0" aria-hidden="true" />
          {item.count > 1 ? `${item.count} ${plural}` : label}
          {item.unread && <span className="ml-auto text-xs text-muted-foreground">Unread</span>}
        </span>
        <span className="flex flex-wrap items-center gap-x-2 text-xs text-muted-foreground">
          <ItemActor item={item} />
          <span>
            <Untrusted
              text={item.feature === null ? "Planner" : (item.feature_name ?? item.feature)}
            />
          </span>
          <ItemTime at={item.at} />
        </span>
        <span className="block font-medium">
          <Untrusted text={item.place_label} />
        </span>
        {item.excerpt && (
          <span className="block text-muted-foreground">
            <Untrusted text={item.excerpt} />
          </span>
        )}
        {closed && (
          <span className="block text-xs">
            <Untrusted text={closed} />
          </span>
        )}
      </a>
      {!item.unread && (
        <Button
          type="button"
          variant="ghost"
          size="sm"
          className="ml-1 plan-button"
          disabled={busy}
          onClick={() => {
            link.current?.focus();
            onMarkUnread(item.key);
          }}
        >
          Mark unread
        </Button>
      )}
    </li>
  );
}
