import { useAtom, useAtomValue, useSetAtom } from "jotai";
import { PanelRightClose } from "lucide-react";
import { useLayoutEffect, useRef, type RefObject } from "react";

import { useMediaQuery } from "@/lib/use-media-query";
import { HeaderButton } from "@/plan/header/header-buttons";
import { Count } from "@/plan/ui/count";
import { mentionCountForFeatureAtom, mentionCountWords } from "./chat-mentions";
import { ChatGlyph, STATE_NAME } from "./chat-state-glyph";
import { MentionNoticeHost } from "./mention-notice";
import { roomAudienceAtom } from "./room-audience";
import { waitingDecisionsAtom } from "./decision-counts";
import { roomFeatureAtom } from "./room-panel-state";
import { CHAT_PANEL_ID, chatCollapsedAtom, chatSheetOpenAtom, DESKTOP } from "./sheet-state";
import { shownSessionAtom } from "./shown-session";
import "./chat-mentions.css";

const TRIGGER = "[data-chat-sheet-trigger]";
const COLLAPSE = "[data-chat-collapse]";

/** The count is drawn for sight; the button's accessible name carries it for everyone else. */
function PermissionCount() {
  const count = useAtomValue(waitingDecisionsAtom);
  return count ? <Count>{count}</Count> : null;
}

/** The mentions the button counts: none on a solo planner, whose chats name nobody. */
function useMentionCount(): number {
  const people = useAtomValue(roomAudienceAtom) === "people";
  const count = useAtomValue(mentionCountForFeatureAtom)(useAtomValue(roomFeatureAtom));
  return people ? count : 0;
}

/**
 * How many times the feature's chats mention the reader and they have yet to look: "@2", the
 * at-sign setting it apart from the decisions count beside it. Drawn for sight, as that count is.
 */
function MentionCount() {
  const count = useMentionCount();
  return count ? <Count prefix="@">{count}</Count> : null;
}

/** An aria-label replaces a button's contents, so the state and counts are spelled into the name. */
function useChatButtonName(verb: string): string {
  const session = useAtomValue(shownSessionAtom);
  const decisions = useAtomValue(waitingDecisionsAtom);
  const mentions = useMentionCount();
  const parts = [verb];
  if (decisions > 0) parts.push(`${decisions} decision${decisions === 1 ? "" : "s"} waiting`);
  else if (session) parts.push(STATE_NAME[session.state]);
  if (mentions > 0) parts.push(mentionCountWords(mentions));
  return parts.join(", ");
}

/**
 * The header's Chat button, always present on a chat route. Where the panel is a sheet it opens it; where
 * the panel docks it is the disclosure for the side panel (`aria-expanded` while the panel is open) and a
 * click collapses or expands it, so the decisions waiting and the mentions unread stay in sight
 * either way. The notice of a new mention hangs under it.
 */
export function ChatSheetButton() {
  const desktop = useMediaQuery(DESKTOP);
  const [open, setOpen] = useAtom(chatSheetOpenAtom);
  const [collapsed, setCollapsed] = useAtom(chatCollapsedAtom);
  const verb = !desktop ? "Open chat" : collapsed ? "Expand chat" : "Collapse chat";
  const name = useChatButtonName(verb);
  return (
    <>
      <HeaderButton
        lead={<ChatGlyph />}
        label="Chat"
        className="chat-trigger"
        data-chat-sheet-trigger
        aria-label={name}
        aria-haspopup={desktop ? undefined : "dialog"}
        aria-expanded={desktop ? !collapsed : open}
        aria-controls={desktop ? CHAT_PANEL_ID : undefined}
        onClick={() => (desktop ? setCollapsed(!collapsed) : setOpen(true))}
      >
        <PermissionCount />
        <MentionCount />
      </HeaderButton>
      <MentionNoticeHost />
    </>
  );
}

/**
 * The side panel's own control, in the end corner of its first line in every view; the header's
 * Chat button expands the panel again. The glyph has no word beside it, so the name is its
 * tooltip too. No key toggles the panel: `c` opens it on the box (composer-hooks.ts).
 */
export function CollapseChatButton() {
  const setCollapsed = useSetAtom(chatCollapsedAtom);
  return (
    <button
      type="button"
      className="chat-head-button"
      data-chat-collapse
      aria-label="Collapse chat"
      title="Collapse chat"
      aria-expanded
      aria-controls={CHAT_PANEL_ID}
      onClick={() => setCollapsed(true)}
    >
      <PanelRightClose size={18} aria-hidden="true" />
    </button>
  );
}

/**
 * Keeps focus when the side panel changes: collapsing with focus inside the panel moves it to the
 * header's Chat button, and expanding after the focus left the page moves it to the panel's Collapse chat.
 * Runs only on a change, so the first render never takes focus.
 */
export function useCollapseFocus(panel: RefObject<HTMLElement | null>, collapsed: boolean): void {
  const was = useRef(collapsed);
  useLayoutEffect(() => {
    if (was.current === collapsed) return;
    was.current = collapsed;
    const active = document.activeElement;
    if (collapsed) {
      if (panel.current?.contains(active)) document.querySelector<HTMLElement>(TRIGGER)?.focus();
    } else if (!active || active === document.body) {
      panel.current?.querySelector<HTMLElement>(COLLAPSE)?.focus();
    }
  }, [collapsed, panel]);
}
