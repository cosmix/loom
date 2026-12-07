import { useAtomValue } from "jotai";
import { SquarePen } from "lucide-react";

import type { ChatRow } from "@/plan/api/schema-rooms";
import { pendingAttachmentsAtom, type ChatAttachment } from "@/plan/attachments";
import { canEditRole, roleForFeatureAtom } from "@/plan/members/role-atoms";
import { StartChatButton, useMayStartChat } from "./chat-bar";
import { PendingChips } from "./chips";
import { OWN_CHOICE } from "./room-nav";
import { canStartChatHereAtom } from "./session-home";

const counted = new Intl.PluralRules("en");

/**
 * What the reader holds, counted in the words the rows use for it (chat-list-row.tsx,
 * `quietLine`): "1 passage", "2 files", and "3 attachments" for some of each.
 */
export function heldWords(pending: ChatAttachment[]): string {
  const files = pending.filter((item) => item.kind === "file").length;
  const one = counted.select(pending.length) === "one";
  if (files === pending.length) return `${pending.length} ${one ? "file" : "files"}`;
  if (files === 0) return `${pending.length} ${one ? "passage" : "passages"}`;
  return `${pending.length} attachments`;
}

/** What a reader may do with what they hold, and where: the facts the tray's sentence turns on. */
type Ways = {
  /** How many attachments are held. */
  count: number;
  /** The reader may start a chat here. */
  mayStart: boolean;
  /** The reader's role starts chats but the server takes none now (Claude is absent). */
  paused: boolean;
  /** The reader's role writes in a chat (a viewer's does not). */
  writes: boolean;
  /** The feature has a chat (`listed`), and one that has not ended (`live`). */
  listed: boolean;
  live: boolean;
};

/**
 * The ways forward, said for the reader's role and the chats there are. The list has no box, so
 * nothing here goes "with the next message": it goes where the reader takes it.
 */
export function nextWords({ count, mayStart, paused, writes, listed, live }: Ways): string {
  const it = count === 1 ? "it" : "them";
  if (!writes) return "Your role reads chats and cannot send in them.";
  if (live) {
    return mayStart
      ? `Open a chat to send ${it} there, or start a new one.`
      : `Open a chat to send ${it} there.`;
  }
  if (paused) return `You can send ${it} once a chat can be started.`;
  if (!mayStart) return `You can send ${it} once a chat is open.`;
  return listed ? `Start a new chat to send ${it}.` : `Start a chat to send ${it}.`;
}

/**
 * The attachments a reader holds while no chat is open (a passage or a file attached from the
 * document), under the rows and outside their scroll, so they never wait unseen: how many, each
 * one removable, and where they can go. Opening a chat or starting one carries them into its box
 * (they are one list for the whole panel, `pendingAttachmentsAtom`), where they go with the next
 * message. New chat stands beside the sentence on a list that has chats; an empty list's own
 * Start a chat is the way there. `PendingChips` stays mounted with nothing held: it keeps the
 * saved draft's attachments and this list the same (pending-draft.ts), and draws an upload's note.
 */
export function PendingTray({ feature, rows }: { feature: string; rows: ChatRow[] | undefined }) {
  const pending = useAtomValue(pendingAttachmentsAtom);
  const mayStart = useMayStartChat();
  const paused = useAtomValue(canStartChatHereAtom) && !mayStart;
  const role = useAtomValue(roleForFeatureAtom)(feature);
  const writes = canEditRole(role) || role === "commenter";
  const holding = pending.length > 0;
  const listed = (rows?.length ?? 0) > 0;
  const live = rows?.some((row) => row.state !== "ended") ?? false;
  return (
    <div className="chat-list-tray">
      {holding && (
        <h3 className="chat-list-tray-title">
          {heldWords(pending)} {writes ? "ready to send" : "held"}
        </h3>
      )}
      <PendingChips />
      {holding && rows !== undefined && (
        <div className="chat-list-tray-next">
          <p>{nextWords({ count: pending.length, mayStart, paused, writes, listed, live })}</p>
          {mayStart && listed && (
            <span className={OWN_CHOICE}>
              <StartChatButton>
                <SquarePen aria-hidden="true" /> New chat
              </StartChatButton>
            </span>
          )}
        </div>
      )}
    </div>
  );
}
