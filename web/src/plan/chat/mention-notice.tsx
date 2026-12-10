import { useAtom, useAtomValue, useStore } from "jotai";
import { AtSign, X } from "lucide-react";
import { useEffect } from "react";
import { useLocation, useNavigate } from "react-router";

import { openRoom } from "@/plan/live/person-actions";
import { shownMentionsAtom, mentionNoticeAtom, type MentionNotice } from "./chat-mentions";
import { selectRoomAtom } from "./room-model";
import { screenOfPath } from "./session-home";
import { Untrusted } from "./visible-controls";
import "./chat-mentions.css";

/**
 * Opens the notice's chat in the panel: the notice goes, the route changes when the page is another
 * feature's, and `openRoom` selects the chat once the screen shows its feature.
 */
function useOpenChat(notice: MentionNotice): () => void {
  const store = useStore();
  const navigate = useNavigate();
  const { pathname } = useLocation();
  return () => {
    store.set(mentionNoticeAtom, null);
    if (screenOfPath(pathname).feature !== notice.feature) {
      void navigate(`/f/${encodeURIComponent(notice.feature)}`);
    }
    openRoom(store, notice.feature, notice.chat);
  };
}

function NoticeCard({ notice, dismiss }: { notice: MentionNotice; dismiss: () => void }) {
  const open = useOpenChat(notice);
  return (
    <div className="chat-mention-notice" data-slot="popover-content">
      <AtSign className="chat-mention-notice-glyph" aria-hidden="true" />
      <p className="chat-mention-notice-text">
        <strong>
          <Untrusted text={notice.by} />
        </strong>{" "}
        mentioned you in{" "}
        <strong>
          <Untrusted text={notice.title} />
        </strong>
      </p>
      <button
        type="button"
        className="plan-button"
        data-look="secondary"
        data-size="sm"
        onClick={open}
      >
        Open
      </button>
      <button
        type="button"
        className="plan-button"
        data-look="quiet"
        data-size="icon-sm"
        aria-label="Dismiss"
        onClick={dismiss}
      >
        <X aria-hidden="true" />
      </button>
    </div>
  );
}

/**
 * "<Name> mentioned you in <chat title>", with Open and Dismiss: what a reader sees of a mention
 * that did not open its chat by itself (mention-arrival.ts): the panel is closed, shows another
 * chat or session, is being typed in, belongs to another feature, or the tab is not being looked
 * at. It is not raised while the chat sheet of a narrow screen is open, whose own "Chats that
 * mention you" lines cover it. It floats under the header's Chat button (chat-mentions.css anchors
 * it there), where the count it explains is, and it is a raised surface as a popover is. The live
 * region is on the page before any notice, so a screen reader hears one arrive. Raised with
 * `raiseMentionNotice` (chat-mentions.ts); it goes when its chat is opened by any route, and when
 * `chatMentionsAtom` no longer holds the mention (read in another tab or through the inbox).
 */
export function MentionNoticeHost() {
  const [notice, setNotice] = useAtom(mentionNoticeAtom);
  const selected = useAtomValue(selectRoomAtom);
  const mentions = useAtomValue(shownMentionsAtom);
  useEffect(() => {
    if (notice === null) return;
    const unread = mentions.some(
      ({ feature, chat }) => feature === notice.feature && chat === notice.chat,
    );
    if (selected === notice.chat || !unread) setNotice(null);
  }, [notice, selected, mentions, setNotice]);
  return (
    <div role="status" className="chat-mention-notice-host z-50">
      {notice && <NoticeCard notice={notice} dismiss={() => setNotice(null)} />}
    </div>
  );
}
