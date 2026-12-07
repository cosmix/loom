import { useAtomValue, useSetAtom } from "jotai";
import { X } from "lucide-react";

import type { SessionView } from "@/plan/api/schema-chat";
import { BackgroundLine, useBackgroundDisclosure } from "./background-line";
import { BackgroundList } from "./background-list";
import { ChatList } from "./chat-list";
import { CollapseChatButton } from "./panel-collapse";
import { StopRunButton } from "./pressure/stop-run";
import { usePressureRun } from "./pressure/use-pressure";
import { EndRoomButton, RoomHead } from "./room-head";
import { roomSnapshotAtom } from "./room-model";
import { roomFeatureAtom } from "./room-panel-state";
import { canStartChatHereAtom, panelSessionAtom, sessionHomeAtom } from "./session-home";
import { chatSheetOpenAtom } from "./sheet-state";
import { hasStateWords, StateLine } from "./state-line";
import { NewChatButton } from "./start-chat";
import { useSessionBrief, type BriefState } from "./use-session-brief";
import { contextDocumentAtom } from "./viewed-document";
import { Untrusted, visibleControls } from "./visible-controls";

/**
 * What the head calls a session. Only an authoring chat this server started has a brief; a pressure
 * test never does, and a chat recovered after a restart has lost its. `session.name` is the process
 * label (`loom plan: chat`, `recovered authoring session`), so it is a title only when it starts
 * like one.
 */
function headTitle(session: SessionView | null, brief: BriefState, canStart: boolean): string {
  if (!session) return canStart ? "New chat" : "Chat";
  if (brief.status === "ready") return brief.brief.label;
  if (session.kind === "pressure") return "Pressure test";
  if (brief.status === "loading") return "Chat";
  return /^\p{Lu}/u.test(session.name) ? session.name : "Chat";
}

/** The place the chat concerns: its session's feature or plan, else the document being read. */
function usePlace(session: SessionView | null): string {
  const home = useAtomValue(sessionHomeAtom);
  const viewed = useAtomValue(contextDocumentAtom);
  if (session) return home?.title ?? "";
  return viewed.kind !== null ? visibleControls(viewed.name) : "";
}

/**
 * The panel's head, drawn with or without a session: the title over a sub-line (the state in a few
 * words, or the background tasks an idle chat waits on, then the place the chat concerns), the
 * list of those tasks under it while its disclosure is pressed, and New chat at the side beside
 * Close chat in the sheet or Collapse chat in the side panel. It has no menu: ending a chat is New
 * chat. A pressure run's head is this one too: its sub-line names the round, and Stop stands at
 * the side while the run is live. Both bodies of panel.tsx render this head. On a feature the
 * Chats bar comes first and holds New chat and the close control, so the head under it is the open
 * chat's alone.
 */
export function PanelHead({ sheet }: { sheet: boolean }) {
  const feature = useAtomValue(roomFeatureAtom);
  const room = useAtomValue(roomSnapshotAtom);
  const chat = feature !== null && room?.chat.feature === feature ? room.chat : null;
  return (
    <>
      {feature !== null && <ChatList feature={feature} end={<CloseControl sheet={sheet} />} />}
      {chat ? (
        <header className="chat-head">
          <RoomHead chat={chat} />
          <div className="chat-head-side">
            <EndRoomButton chat={chat} />
          </div>
        </header>
      ) : (
        <SessionHead sheet={sheet} featureRoom={feature !== null} />
      )}
    </>
  );
}

function CloseControl({ sheet }: { sheet: boolean }) {
  const setOpen = useSetAtom(chatSheetOpenAtom);
  if (!sheet) return <CollapseChatButton />;
  return (
    <button
      type="button"
      className="chat-head-button"
      aria-label="Close chat"
      onClick={() => setOpen(false)}
    >
      <X size={15} aria-hidden="true" />
    </button>
  );
}

function SessionHead({ sheet, featureRoom }: { sheet: boolean; featureRoom: boolean }) {
  const session = useAtomValue(panelSessionAtom);
  const canStart = useAtomValue(canStartChatHereAtom) && !featureRoom;
  const title = headTitle(session, useSessionBrief(session?.id ?? null), canStart);
  const place = usePlace(session);
  const background = useBackgroundDisclosure(session);
  const run = usePressureRun();
  const pressure = session?.kind === "pressure" ? run : null;
  // A feature's panel with no chat open has one heading, the guide's (room-guide.tsx).
  if (featureRoom && !session) return null;
  return (
    <header className="chat-head">
      <div className="chat-head-text">
        {/* The focus fallback for dialogs whose opener has left the page (see BriefDialog). */}
        {/* The title keeps one line; `title` holds the whole text when it is cut short. */}
        <h2
          className="chat-head-title"
          tabIndex={-1}
          data-chat-heading
          data-new={!session && canStart ? "" : undefined}
          title={visibleControls(title)}
        >
          <Untrusted text={title} />
        </h2>
        <div className="chat-head-sub">
          <StateLine />
          <BackgroundLine disclosure={background} />
          {place && (
            <span className="chat-head-place">
              {hasStateWords(session, background.unended, pressure) && " · "}
              <Untrusted text={place} />
            </span>
          )}
        </div>
        {/* After the sub-line, which clips what it holds. */}
        <BackgroundList disclosure={background} />
      </div>
      <div className="chat-head-side">
        {pressure && <StopRunButton key={pressure.started_ms} run={pressure} />}
        {!featureRoom && <NewChatButton variant="head" />}
        {!featureRoom && <CloseControl sheet={sheet} />}
      </div>
    </header>
  );
}
