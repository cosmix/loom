import { useId } from "react";

import { LoadState } from "@/plan/ui/load-state";

import { kinds } from "./inbox-item";

import "./inbox-empty.css";

/** What reaches someone's inbox, in the order they meet it, each with its item's glyph. */
const ARRIVALS = [
  {
    glyph: kinds.mention.glyph,
    name: "Mentions",
    detail: "Someone writes @ and your name in a chat or a comment.",
  },
  {
    glyph: kinds.reply.glyph,
    name: "Replies",
    detail: "Someone answers a comment or a thread you started.",
  },
  {
    glyph: kinds.review_request.glyph,
    name: "Review requests and answers",
    detail: "You are asked to review a plan or section, or someone answers your request.",
  },
  {
    glyph: kinds.prompt.glyph,
    name: "Prompts",
    detail: "Claude is waiting for your answer in a chat you started.",
  },
  {
    glyph: kinds.role_change.glyph,
    name: "Role changes",
    detail: "An owner changes what you can do on a feature.",
  },
] as const;

/** The one line under the popover's heading: what the inbox is for. */
export function InboxLede() {
  return <p className="plan-fine inbox-lede">Where people and Claude ask for your attention.</p>;
}

/**
 * An inbox with nothing in it: the empty state's figure and title, a legend of what arrives here
 * drawn with the items' own glyphs, and how to reach someone else in return.
 */
export function InboxEmpty() {
  const label = useId();
  return (
    <div className="inbox-empty">
      <div role="status" className="inbox-empty__state">
        <LoadState state="empty" size="compact" title="Your inbox is empty." />
      </div>
      <h3 className="inbox-empty__label" id={label}>
        What arrives here
      </h3>
      <ul className="inbox-arrivals" aria-labelledby={label}>
        {ARRIVALS.map(({ glyph: Glyph, name, detail }) => (
          <li key={name} className="inbox-arrival">
            <Glyph className="inbox-arrival__glyph" aria-hidden="true" />
            <span className="inbox-arrival__name">{name}</span>
            <span className="inbox-arrival__detail">{detail}</span>
          </li>
        ))}
      </ul>
      <p className="inbox-reach">
        To reach someone else, write <span className="inbox-reach__term">@name</span> in a chat or a
        comment, or use <span className="inbox-reach__term">Request review</span> on a plan or
        section.
      </p>
    </div>
  );
}

/** A filtered list with nothing left in it, and the way back to every item. */
export function InboxNoMatch({ clear }: { clear: () => void }) {
  return (
    <div className="inbox-no-match">
      <p role="status" className="plan-empty">
        No matching items.
      </p>
      <button
        type="button"
        className="plan-button"
        data-look="secondary"
        data-size="sm"
        onClick={clear}
      >
        Clear filters
      </button>
    </div>
  );
}
