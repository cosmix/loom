import { useAtomValue } from "jotai";

import type { SessionView } from "@/plan/api/schema-chat";
import { BackgroundLine, useBackgroundDisclosure } from "./background-line";
import { BackgroundList } from "./background-list";
import { ChatBar, CloseControl } from "./chat-bar";
import { MentionLines } from "./chat-mention-lines";
import { StopRunButton } from "./pressure/stop-run";
import { usePressureRun } from "./pressure/use-pressure";
import { RoomHead } from "./room-head";
import { roomListsAtom, roomSnapshotAtom, selectRoomAtom } from "./room-model";
import { roomFeatureAtom, roomViewAtom } from "./room-panel-state";
import { canStartChatHereAtom, panelSessionAtom, sessionHomeAtom } from "./session-home";
import { hasStateWords, StateLine } from "./state-line";
import { NewChatButton } from "./start-chat";
import { useSessionBrief, type BriefState } from "./use-session-brief";
import { contextDocumentAtom } from "./viewed-document";
import { Untrusted, visibleControls } from "./visible-controls";
import "./room.css";

/**
 * What the head calls a session. Only an authoring chat this server started has a brief; a pressure
 * test never does, and a chat recovered after a restart has lost its. `session.name` is the process
 * label (`loom plan: chat`, `recovered authoring session`), so it is a title only when it starts
 * like one, whether the brief is still loading or never comes, so a title does not flip from
 * "Chat" to the name when the request settles.
 */
function headTitle(session: SessionView | null, brief: BriefState, canStart: boolean): string {
  if (!session) return canStart ? "New chat" : "Chat";
  if (brief.status === "ready") return brief.brief.label;
  if (session.kind === "pressure") return "Pressure test";
  return /^\p{Lu}/u.test(session.name) ? session.name : "Chat";
}

/** The place the chat concerns: its session's feature or plan, else the document being read. */
function usePlace(session: SessionView | null): string {
  const home = useAtomValue(sessionHomeAtom);
  const viewed = useAtomValue(contextDocumentAtom);
  if (session) return home?.title ?? "";
  return viewed.kind !== null ? visibleControls(viewed.name) : "";
}

/** The title of the session shown here, as its head and its row in the chats list say it. */
export function useSessionTitle(session: SessionView | null): string {
  return headTitle(session, useSessionBrief(session?.id ?? null), false);
}

/**
 * The panel's head. Off a hosted feature it is the session's: the title over a sub-line (the
 * state in a few words, or the background tasks an idle chat waits on, then the place the chat
 * concerns), the list of those tasks under it while its disclosure is pressed, and New chat at
 * the side beside Close chat in the sheet or Collapse chat in the side panel. It has no menu:
 * ending a chat is New chat. A pressure run's head is this one too: its sub-line names the round,
 * and Stop stands at the side while the run is live. On a hosted feature the head is the room
 * panel's, below.
 */
export function PanelHead({ sheet }: { sheet: boolean }) {
  const feature = useAtomValue(roomFeatureAtom);
  if (feature === null) return <SessionHead sheet={sheet} featureRoom={false} />;
  return <RoomPanelHead feature={feature} sheet={sheet} />;
}

/**
 * A hosted feature's head: the bar (chat-bar.tsx), the same first line in every view, then what
 * the view is. The list is its own title, "Chats" with their count. A chat has its title, people
 * and state under the bar, and a line for each other chat that mentions the reader. A new chat
 * says so, in the bar itself when the feature has no chat to go back to. A session that is no
 * room keeps its own head under the bar.
 */
function RoomPanelHead({ feature, sheet }: { feature: string; sheet: boolean }) {
  const view = useAtomValue(roomViewAtom);
  const rows = useAtomValue(roomListsAtom).get(feature);
  const room = useAtomValue(roomSnapshotAtom);
  const selected = useAtomValue(selectRoomAtom);
  const session = useAtomValue(panelSessionAtom);
  const bar = { feature, sheet };
  if (view === "list") return <ChatBar {...bar} newChat title="Chats" count={rows?.length} />;
  if (view === "new") {
    if (!rows?.length && session === null) return <ChatBar {...bar} title="New chat" />;
    return (
      <>
        <ChatBar {...bar} back="Back to chats" />
        <header className="chat-head chat-room-head">
          <h2 className="chat-head-title" tabIndex={-1} data-chat-heading>
            New chat
          </h2>
        </header>
      </>
    );
  }
  if (view === "session") {
    return (
      <>
        <ChatBar {...bar} newChat back="Chats" />
        <SessionHead sheet={sheet} featureRoom />
      </>
    );
  }
  // An opening chat is headed from its row until its snapshot arrives.
  const open = room?.chat.feature === feature ? room.chat : null;
  const chat = open ?? rows?.find((row) => row.id === selected) ?? null;
  return (
    <>
      <ChatBar {...bar} newChat back="Back to chats" />
      {chat && <RoomHead chat={chat} />}
      <MentionLines feature={feature} seen={selected} />
    </>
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
