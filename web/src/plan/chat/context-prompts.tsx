import { atom, useAtomValue, useStore } from "jotai";
import type { JSX } from "react";

import { repoRel } from "@/plan/files/address";
import { featureOfDocPath } from "@/plan/feature/source-href";
import { openQuestionsAtom } from "@/plan/review/live";
import { traceAtom, type TraceState } from "@/plan/trace/state";
import { composeAfterAtom, focusComposerAtom } from "./composer-hooks";
import { draftAtom } from "./drafts";
import { sessionAtom } from "./model";
import { roomDraftAtom, roomDraftsAtom, type RoomTarget } from "./room-drafts";
import { isActiveSession } from "./session-home";
import { shownSessionAtom } from "./shown-session";
import { contextDocumentAtom, type ViewedKind } from "./viewed-document";

const PROMPTS: Record<NonNullable<ViewedKind>, readonly string[]> = {
  vision: ["Which sections does this imply?", "What is still undecided?"],
  "product-overview": ["What are the main decisions here?", "What is still undecided?"],
  section: [
    "What does this section decide?",
    "What does this conflict with?",
    "Change this section so that",
  ],
  metaplan: ["Is the plan order right?", "Which plan carries the most risk?"],
  plan: [
    "What could go wrong with this plan?",
    "Does this cover what its sections ask for?",
    "Change this plan so that",
  ],
  file: [],
};

const OPEN_ITEMS_PROMPT: Partial<Record<NonNullable<ViewedKind>, string>> = {
  section: "Address all open items in this section",
  plan: "Address all open items in this plan",
};

/** What a path outside every feature reads for its trace; nothing ever sets it. */
const noTraceAtom = atom<TraceState>({ trace: null, error: null });

/** The prompts for a kind of page; none for a file or for no page. */
export function promptsOf(kind: ViewedKind): readonly string[] {
  return kind === null ? [] : PROMPTS[kind];
}

/** The open-items prompt for a kind of page, or null where the kind has none. */
export function openItemsPromptOf(kind: ViewedKind): string | null {
  return kind === null ? null : (OPEN_ITEMS_PROMPT[kind] ?? null);
}

/** The document's open questions plus its My call markers, as far as the browser knows them. */
function useOpenItemCount(path: string | null): number {
  const questions = useAtomValue(openQuestionsAtom);
  const feature = path === null ? null : featureOfDocPath(path);
  const { trace } = useAtomValue(feature === null ? noTraceAtom : traceAtom(feature));
  if (path === null) return 0;
  const target = repoRel(path);
  const document = trace?.documents.find((item) => repoRel(item.path) === target);
  return (questions[target] ?? 0) + (document?.my_calls ?? 0);
}

/** What a composer with no room reads for its room draft; never set. */
const noRoomDraftAtom = atom({ text: "" });

/** The draft a prompt goes into: the session composer's, or a room's box when `room` is given. */
function usePromptDraft(room: RoomTarget | undefined) {
  const store = useStore();
  const draft = useAtomValue(draftAtom);
  const own = useAtomValue(room ? roomDraftAtom(room) : noRoomDraftAtom);
  const empty = room
    ? own.text.trim() === ""
    : draft.text.trim() === "" && draft.attachments.length === 0;
  const put = (text: string) => {
    if (room) {
      store.set(roomDraftsAtom, room, (old) => ({ ...old, text }));
      return;
    }
    // On a concluded chat the click chooses to write after it; see composeAfterAtom.
    const shown = store.get(shownSessionAtom);
    if (shown?.state === "ended" || shown?.state === "failed") {
      store.set(composeAfterAtom, shown.id);
    }
    store.set(draftAtom, (old) => ({ ...old, text }));
  };
  return { empty, put };
}

/**
 * Starting points for the page being read, shown while no chat runs and the draft is empty, as a
 * row of suggestion pills (`.hearth-pill`, ui/hearth.css) above the composer box. A section or a
 * plan with open items leads with the open-items pill. A click puts the words in the composer and
 * focuses it; nothing is sent, so a click costs nothing. On a concluded chat it also brings the
 * composer in place of New chat. With `room`, the words go into that room's draft.
 */
export function ContextPrompts({ room }: { room?: RoomTarget }): JSX.Element | null {
  const store = useStore();
  const { kind, path } = useAtomValue(contextDocumentAtom);
  const { empty, put } = usePromptDraft(room);
  const running = isActiveSession(useAtomValue(sessionAtom));
  const openItems = useOpenItemCount(path);
  const pill = openItemsPromptOf(kind);
  const prompts = pill !== null && openItems > 0 ? [pill, ...promptsOf(kind)] : promptsOf(kind);
  if (running || !empty || prompts.length === 0) return null;
  const fill = (prompt: string) => {
    put(prompt);
    store.set(focusComposerAtom, true);
  };
  return (
    <ul aria-label="Suggested prompts" className="chat-context-prompts">
      {prompts.map((prompt) => (
        <li key={prompt}>
          <button type="button" className="hearth-pill" onClick={() => fill(prompt)}>
            {prompt}
          </button>
        </li>
      ))}
    </ul>
  );
}
