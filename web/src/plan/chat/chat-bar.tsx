import { useAtomValue, useSetAtom } from "jotai";
import { ChevronLeft, SquarePen, X } from "lucide-react";
import type { ReactNode } from "react";

import { hostedStoppingReasonAtom, serverInfoAtom } from "@/plan/state/atoms";
import { Count } from "@/plan/ui/count";
import { DisabledReason, type ButtonLook } from "@/plan/ui/disabled-reason";
import { shownMentionsAtom, mentionCountWords, unseenMentions } from "./chat-mentions";
import { otherChatsWaitingAtom } from "./decision-counts";
import { CollapseChatButton } from "./panel-collapse";
import { roomAudienceAtom } from "./room-audience";
import { selectRoomAtom } from "./room-model";
import { OWN_CHOICE, useRoomNav } from "./room-nav";
import { canStartChatHereAtom } from "./session-home";
import { chatSheetOpenAtom } from "./sheet-state";
import "./chat-bar.css";

/** The panel's own control, in the bar's end corner: Close chat in the sheet, Collapse chat docked. */
export function CloseControl({ sheet }: { sheet: boolean }) {
  const setOpen = useSetAtom(chatSheetOpenAtom);
  if (!sheet) return <CollapseChatButton />;
  return (
    <button
      type="button"
      className="chat-head-button"
      aria-label="Close chat"
      title="Close chat"
      onClick={() => setOpen(false)}
    >
      <X size={18} aria-hidden="true" />
    </button>
  );
}

/** Whether New chat is offered: to a person who may start a chat here, on a server that takes one. */
export function useMayStartChat(): boolean {
  const canStart = useAtomValue(canStartChatHereAtom);
  const readOnly = (useAtomValue(serverInfoAtom)?.read_only.length ?? 0) > 0;
  return canStart && !readOnly;
}

const waitingWords = (count: number) =>
  count === 1 ? "1 other chat needs an answer" : `${count} other chats need an answer`;

/**
 * The way to the feature's chats from anywhere else in the panel. It wears the count of the
 * mentions waiting in the other chats, the pill the header's Chat button wears (on a solo planner,
 * the count of the other chats that need an answer), so either is in sight from inside any chat.
 */
function ChatsButton({ feature, name }: { feature: string; name: string }) {
  const nav = useRoomNav();
  const seen = useAtomValue(selectRoomAtom);
  const count = unseenMentions(useAtomValue(shownMentionsAtom), feature, seen).reduce(
    (sum, mention) => sum + mention.count,
    0,
  );
  const others = useAtomValue(otherChatsWaitingAtom);
  // A hosted bar counts mentions alone; a solo one has none, and says which chats wait.
  const waiting = useAtomValue(roomAudienceAtom) === "claude" ? others : 0;
  const parts = [name];
  if (count > 0) parts.push(`${mentionCountWords(count)} in other chats`);
  if (waiting > 0) parts.push(waitingWords(waiting));
  return (
    <button
      type="button"
      className="chat-bar-back"
      aria-label={parts.join(", ")}
      onClick={nav.list}
    >
      <ChevronLeft aria-hidden="true" />
      Chats
      {count > 0 && (
        <span className="chat-mention-count" data-at="" aria-hidden="true">
          {count}
        </span>
      )}
      {waiting > 0 && <Count>{waiting}</Count>}
    </button>
  );
}

/**
 * The line under the bar that says why a new chat is blocked. One panel is mounted at a time (the
 * docked one or the sheet), so one id names it for every button that starts a chat.
 */
const START_REASON_ID = "chat-start-reason";

/**
 * A button that opens the new chat: the bar's New chat, and the list's own (Start a chat in a
 * list with no chat, New chat beside the attachments a reader holds). Blocked (the planner is
 * restarting), it stays in place and is described by the bar's reason line, which is drawn once.
 */
export function StartChatButton({
  look = "secondary",
  children,
}: {
  look?: ButtonLook;
  children: ReactNode;
}) {
  const nav = useRoomNav();
  const stopping = useAtomValue(hostedStoppingReasonAtom);
  return (
    <DisabledReason
      reason={stopping}
      reasonId={START_REASON_ID}
      onClick={nav.startNew}
      look={look}
      shape="pill"
    >
      {children}
    </DisabledReason>
  );
}

/**
 * The first line of a feature's panel, the same in every view: at its start the way back to the
 * chats, or the view's title when there is nowhere to go back to (`title`: the list itself, with
 * the `count` of its chats); at its end New chat, for a person who may start one, and the panel's
 * own control in the corner. `back` names the Chats button ("Back to chats"; "Chats" from a
 * session, which is not one of them). A blocked New chat says why on a line under the bar.
 */
export function ChatBar({
  feature,
  sheet,
  back,
  title,
  count = 0,
  newChat = false,
}: {
  feature: string;
  sheet: boolean;
  back?: string;
  title?: string;
  count?: number;
  newChat?: boolean;
}) {
  const offered = useMayStartChat() && newChat;
  const stopping = useAtomValue(hostedStoppingReasonAtom);
  return (
    <div className={`chat-bar ${OWN_CHOICE}`}>
      {back !== undefined ? (
        <ChatsButton feature={feature} name={back} />
      ) : (
        <h2 className="chat-head-title chat-bar-title" tabIndex={-1} data-chat-heading>
          {title}
          {count > 0 && <span className="chat-bar-count"> {count}</span>}
        </h2>
      )}
      <div className="chat-head-side">
        {offered && (
          <span className="chat-bar-new">
            <StartChatButton>
              <SquarePen aria-hidden="true" /> New chat
            </StartChatButton>
          </span>
        )}
        <CloseControl sheet={sheet} />
      </div>
      {offered && stopping && (
        <p id={START_REASON_ID} className="plan-fine chat-bar-reason">
          {stopping}
        </p>
      )}
    </div>
  );
}
