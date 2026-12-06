import { useAtomValue } from "jotai";
import { useId, useState } from "react";
import { Link } from "react-router";

import type { KickoffDraftView } from "@/plan/api/schema-kickoff";
import { Untrusted } from "@/plan/chat/visible-controls";
import { modifiedLabel } from "@/plan/home/standalone-order";
import { draftTitle, kickoffHref } from "@/plan/new/kickoff-state";
import { kickoffDraftsAtom } from "@/plan/state/atoms";
import { ActivityGlyph } from "@/plan/ui/activity-glyphs";
import { plural } from "@/plan/ui/plural";

import "./drafts-shelf.css";

function newestFirst(a: KickoffDraftView, b: KickoffDraftView): number {
  return Date.parse(b.updated_at) - Date.parse(a.updated_at);
}

function firstLine(problem: string | null): string | null {
  const line = problem?.split("\n").find((text) => text.trim() !== "");
  return line?.trim() ?? null;
}

/**
 * One draft as one link: its title, its problem's first line, how long ago it changed and its
 * state, the status dot beside the word (live while the conversation is open, still once set
 * aside).
 */
function DraftRow({ draft, now }: { draft: KickoffDraftView; now: number }) {
  const problem = firstLine(draft.problem);
  const changed = modifiedLabel(draft.updated_at, now);
  return (
    <li>
      <Link to={kickoffHref(draft.session)} className="drafts-shelf__row">
        <span className="drafts-shelf__title">
          <Untrusted text={draftTitle(draft)} />
        </span>
        {problem !== null && (
          <span className="drafts-shelf__problem">
            <Untrusted text={problem} />
          </span>
        )}
        {changed !== null && (
          <time className="drafts-shelf__age" dateTime={draft.updated_at} title={changed.title}>
            {changed.text}
          </time>
        )}
        <span className="drafts-shelf__status plan-status" data-live={draft.live}>
          <ActivityGlyph kind="running" paused={!draft.live} />
          <span className="drafts-shelf__state">{draft.live ? "open" : "set aside"}</span>
        </span>
      </Link>
    </li>
  );
}

/**
 * Kickoffs that were started and not finished: a conversation still running, or one set aside.
 * A quiet list under the invitation, newest first; each row opens `/new?session=<id>`. Nothing
 * renders when there are none.
 */
export function DraftsShelf() {
  const headingId = useId();
  const drafts = useAtomValue(kickoffDraftsAtom);
  // One clock per mount: every row's age is measured from the same moment.
  const [now] = useState(() => Date.now());
  if (drafts.length === 0) return null;
  return (
    <section aria-labelledby={headingId} className="drafts-shelf">
      <div className="drafts-shelf__head">
        <h2 id={headingId} className="plan-section-title">
          Unfinished
        </h2>
        <span className="plan-fine">{plural(drafts.length, "conversation")}</span>
      </div>
      <ul className="drafts-shelf__list">
        {[...drafts].sort(newestFirst).map((draft) => (
          <DraftRow key={draft.session} draft={draft} now={now} />
        ))}
      </ul>
    </section>
  );
}
