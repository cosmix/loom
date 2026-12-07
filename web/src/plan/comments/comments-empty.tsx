import { AtSign, MessageSquarePlus, TextSelect } from "lucide-react";

import { LoadState } from "@/plan/ui/load-state";

import "./comments-empty.css";

/** How a thread starts, each way led by the glyph of the control that starts it. */
const WAYS = [
  {
    glyph: TextSelect,
    name: "On a passage",
    detail: "Select words in a document, then choose Comment.",
  },
  {
    glyph: MessageSquarePlus,
    name: "On a whole document",
    detail: "Choose Comment on document above its text.",
  },
] as const;

/**
 * No threads at all: the empty state's figure and title, then, for someone who may comment, how
 * a thread starts and how to reach someone with it.
 */
export function CommentsEmpty({ canComment }: { canComment: boolean }) {
  return (
    <div className="comments-empty">
      <div role="status">
        <LoadState state="empty" size="compact" title="No comments yet." />
      </div>
      {canComment && (
        <>
          <ul className="comments-ways" aria-label="How to comment">
            {WAYS.map(({ glyph: Glyph, name, detail }) => (
              <li key={name} className="comments-way">
                <Glyph className="comments-way__glyph" aria-hidden="true" />
                <span className="comments-way__name">{name}</span>
                <span className="comments-way__detail">{detail}</span>
              </li>
            ))}
          </ul>
          <p className="comments-reach">
            <AtSign aria-hidden="true" />
            <span>
              Write <span className="comments-reach__term">@name</span> in a comment to notify
              someone; it reaches their inbox.
            </span>
          </p>
        </>
      )}
    </div>
  );
}

/** Threads exist but the filters hide them all, and the way back to every thread. */
export function CommentsNoMatch({ clear }: { clear: () => void }) {
  return (
    <div className="comments-no-match">
      <p className="plan-empty">No matching threads.</p>
      <button
        type="button"
        className="plan-button"
        data-look="secondary"
        data-size="sm"
        onClick={clear}
      >
        Show all threads
      </button>
    </div>
  );
}
