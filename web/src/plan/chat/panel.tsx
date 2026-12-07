import { useAtom, useAtomValue, useStore } from "jotai";
import { Dialog } from "radix-ui";
import {
  useEffect,
  useId,
  useRef,
  type CSSProperties,
  type JSX,
  type KeyboardEvent,
  type PointerEvent,
} from "react";
import { Link } from "react-router";

import { useMediaQuery } from "@/lib/use-media-query";
import { useReviewLive } from "@/plan/review/live";
import { registerSendToAuthor } from "@/plan/review/send-to-author";
import { readingFaceAtom, readingSizeAtom } from "@/plan/settings/preferences";
import { canAuthorAtom } from "@/plan/state/atoms";
import { AnnouncerRegions, ChatAnnouncer } from "./announcer";
import { useAttention } from "./attention";
import { BriefDialogHost } from "./brief-dialog";
import { PendingChips } from "./chips";
import { ComposerArea } from "./composer";
import { ConnectionBanner, useConnectionDim } from "./connection-banner";
import { FetchGrantLine } from "./fetch-grant-line";
import { useChatSocket } from "./model";
import { offerErrorAtom } from "./offer-error";
import { createOfferStarter, registerAuthoringOffers } from "./offer-flow";
import { useCollapseFocus } from "./panel-collapse";
import { PanelHead } from "./panel-head";
import {
  maxShownRem,
  PANEL_DEFAULT_REM,
  PANEL_MIN_REM,
  PANEL_VARS,
  shownRem,
  useViewportRem,
} from "./panel-width";
import { panelWidthAtom } from "./prefs";
import { PressureFeed } from "./pressure/pressure-feed";
import { usePressureRun } from "./pressure/use-pressure";
import { chooseRoomOffer, RoomOfferHost, RoomOfferStatus } from "./room-offer";
import { RoomContentChunk } from "./room-chunk";
import { roomFeatureAtom, roomViewAtom, useRoomPanel } from "./room-panel-state";
import { ScreenSync } from "./screen-sync";
import { canStartChatHereAtom, elsewhereSessionAtom, sessionHereAtom } from "./session-home";
import { CHAT_PANEL_ID, chatCollapsedAtom, chatSheetOpenAtom, DESKTOP } from "./sheet-state";
import { shownSessionAtom } from "./shown-session";
import { useQueueRefill } from "./stop-control";
import { useComposerShortcut } from "./composer-hooks";
import { useSuggestionFeed } from "./suggestion-cards";
import { Transcript } from "./transcript";
import { Untrusted } from "./visible-controls";
import "./chat.css";
import "./chat-surface.css";

/** The chat socket and attention watcher for routes that mount no ChatPanel, which owns them there. */
function ChatConnection(): null {
  const store = useStore();
  useChatSocket(store);
  useAttention();
  return null;
}

/**
 * Mounts once beside the routed page so offers, Send to author, live review, the announcements
 * and the Brief dialog work at every width, with the sheet closed.
 * `connect` also opens the chat socket and attention watcher, for routes without a ChatPanel.
 * `panel` is false where the page mounts no ChatPanel: the `c` key then has no composer to focus.
 */
export function ChatRegistrations({
  connect = false,
  panel = true,
}: {
  connect?: boolean;
  panel?: boolean;
}): JSX.Element {
  const store = useStore();
  const desktop = useMediaQuery(DESKTOP);
  const sheetOpen = useAtomValue(chatSheetOpenAtom);
  useReviewLive();
  useSuggestionFeed();
  useQueueRefill();
  useComposerShortcut(panel);
  useEffect(() => {
    const starter = createOfferStarter(store);
    const unregisterOffers = registerAuthoringOffers((start) => {
      if (!chooseRoomOffer(store, start))
        return starter.start(start.offer, start.feature, start.text);
    });
    const unregisterSelection = registerSendToAuthor();
    return () => {
      unregisterSelection();
      unregisterOffers();
      starter.dispose();
    };
  }, [store]);
  return (
    <>
      <ScreenSync />
      <ChatAnnouncer inSheet={!desktop && sheetOpen} />
      <BriefDialogHost />
      <RoomOfferHost />
      {connect && <ChatConnection />}
    </>
  );
}

/** A refused offer start, shown inside the panel's landmark until dismissed. */
function OfferError() {
  const [error, setError] = useAtom(offerErrorAtom);
  if (!error) return null;
  return (
    <p role="alert" className="chat-offer-error">
      <span className="mr-auto">
        <Untrusted text={error} />
      </span>
      <button type="button" className="chat-link-button" onClick={() => setError(null)}>
        Dismiss
      </button>
    </p>
  );
}

type Drag = { x: number; width: number; rem: number; pointer: number };

function useResizeDrag(width: number, setWidth: (width: number) => void) {
  const drag = useRef<Drag | null>(null);
  const move = (event: PointerEvent<HTMLDivElement>) => {
    const start = drag.current;
    if (start && start.pointer === event.pointerId)
      setWidth(start.width + (start.x - event.clientX) / start.rem);
  };
  return {
    onPointerDown(event: PointerEvent<HTMLDivElement>) {
      if (event.button !== 0) return;
      event.preventDefault();
      event.currentTarget.setPointerCapture(event.pointerId);
      drag.current = {
        x: event.clientX,
        width,
        pointer: event.pointerId,
        rem: Number.parseFloat(getComputedStyle(document.documentElement).fontSize) || 16,
      };
    },
    onPointerMove: move,
    onPointerUp(event: PointerEvent<HTMLDivElement>) {
      if (drag.current?.pointer !== event.pointerId) return;
      move(event);
      drag.current = null;
      if (event.currentTarget.hasPointerCapture(event.pointerId))
        event.currentTarget.releasePointerCapture(event.pointerId);
    },
    onPointerCancel() {
      drag.current = null;
    },
    onLostPointerCapture() {
      drag.current = null;
    },
    onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
      if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
      event.preventDefault();
      setWidth(width + (event.key === "ArrowLeft" ? 1 : -1));
    },
  };
}

function ResizeHandle() {
  const [preferred, setPreferred] = useAtom(panelWidthAtom);
  const viewport = useViewportRem();
  const max = maxShownRem(viewport);
  const shown = shownRem(preferred, viewport);
  // The reader sets what they see: a drag past what the window allows keeps the most it allows,
  // and a step that changes nothing on screen stores nothing.
  const setShown = (width: number) => {
    const next = Math.min(width, max);
    if (next !== shown) setPreferred(next);
  };
  const handlers = useResizeDrag(shown, setShown);
  // A drag stores fractional rem; the announced values are whole numbers.
  const valueMax = Math.round(max);
  const rem = Math.min(Math.round(shown), valueMax);
  return (
    <div
      role="separator"
      aria-label="Resize chat"
      aria-orientation="vertical"
      tabIndex={0}
      aria-valuemin={PANEL_MIN_REM}
      aria-valuemax={valueMax}
      aria-valuenow={rem}
      aria-valuetext={`${rem} rem`}
      title="Drag to resize, double-click for the default width"
      className="chat-resize-handle"
      style={{ touchAction: "none" }}
      onDoubleClick={() => setPreferred(PANEL_DEFAULT_REM)}
      {...handlers}
    />
  );
}

/** A session this screen does not own: the empty state, and the way to where it is. */
function ElsewhereBody({ sheet }: { sheet: boolean }) {
  const elsewhere = useAtomValue(elsewhereSessionAtom);
  const canAuthor = useAtomValue(canAuthorAtom);
  return (
    <div className="chat-panel-top">
      <PanelHead sheet={sheet} />
      {elsewhere ? (
        <p className="chat-elsewhere">
          <Link to={elsewhere.href}>
            A session in <Untrusted text={elsewhere.title} /> needs you
          </Link>
        </p>
      ) : (
        canAuthor && (
          // Attaching is allowed while no chat is open; the chip would otherwise stay unseen.
          <div className="chat-pending-chips">
            <PendingChips />
          </div>
        )
      )}
      <OfferError />
      <ConnectionBanner />
    </div>
  );
}

/**
 * The panel before any message: no session exists yet, and the first Send starts it. It replaces
 * the transcript, so a fresh page and a cleared chat read the same.
 */
function EmptyChat() {
  const heading = useId();
  const canStart = useAtomValue(canStartChatHereAtom);
  if (!canStart) return null;
  return (
    <section className="chat-empty" aria-labelledby={heading}>
      <h3 id={heading} className="chat-empty-title">
        Let's spec!
      </h3>
      <p className="chat-empty-lede">
        I'll read the documents beside you and write down what we settle. Your first message starts
        the session.
      </p>
    </section>
  );
}

/**
 * The one content area between the head and the composer: a pressure run's rail, a chat's
 * transcript, or the empty state. A pressure session whose run this browser has not been sent
 * shows its transcript.
 */
function ContentArea() {
  const shown = useAtomValue(shownSessionAtom);
  const run = usePressureRun();
  if (!shown) return <EmptyChat />;
  if (shown.kind === "pressure" && run) {
    // Keyed by the run's start, so an opened round and a frozen clock reset with a new run.
    return <PressureFeed key={run.started_ms} run={run} session={shown} />;
  }
  return <Transcript />;
}

function SessionBody({ sheet }: { sheet: boolean }) {
  const shown = useAtomValue(shownSessionAtom);
  const dim = useConnectionDim();
  return (
    <>
      <div className="chat-panel-top">
        <PanelHead sheet={sheet} />
        <OfferError />
        {shown && <FetchGrantLine session={shown} />}
        <ConnectionBanner />
      </div>
      {dim && <p className="chat-last-update">{dim}</p>}
      <ContentArea />
      <ComposerArea />
    </>
  );
}

function HostedRoomBody({ feature, sheet }: { feature: string; sheet: boolean }) {
  const dim = useConnectionDim();
  return (
    <>
      <div className="chat-panel-top">
        <PanelHead sheet={sheet} />
        <OfferError />
        <RoomOfferStatus feature={feature} />
        <ConnectionBanner />
      </div>
      {dim && <p className="chat-last-update">{dim}</p>}
      <RoomContentChunk feature={feature} />
    </>
  );
}

function PanelBody({ sheet }: { sheet: boolean }) {
  const here = useAtomValue(sessionHereAtom);
  const feature = useAtomValue(roomFeatureAtom);
  const view = useAtomValue(roomViewAtom);
  if (feature !== null && view !== "session") {
    return <HostedRoomBody sheet={sheet} feature={feature} />;
  }
  return here ? <SessionBody sheet={sheet} /> : <ElsewhereBody sheet={sheet} />;
}

/** The portal leaves the shell's `[data-loom-plan]` root, which defines the reading face the
 * assistant's prose is set in, so the sheet carries the root's attributes itself. */
function ChatSheet() {
  const [open, setOpen] = useAtom(chatSheetOpenAtom);
  const face = useAtomValue(readingFaceAtom);
  const size = useAtomValue(readingSizeAtom);
  return (
    <Dialog.Root open={open} onOpenChange={setOpen}>
      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 z-50 bg-(--dialog-backdrop)" />
        <Dialog.Content
          data-loom-plan
          data-reading-face={face}
          data-reading-size={String(size)}
          className="chat-sheet fixed inset-y-0 right-0 z-50 outline-none"
          style={PANEL_VARS}
          aria-describedby={undefined}
          onCloseAutoFocus={(event) => {
            const trigger = document.querySelector<HTMLButtonElement>("[data-chat-sheet-trigger]");
            if (trigger) {
              event.preventDefault();
              trigger.focus();
            }
          }}
        >
          <aside aria-label="Chat" className="chat-panel">
            <Dialog.Title className="sr-only">Chat</Dialog.Title>
            <PanelBody sheet />
          </aside>
          {/* The modal hides the page's regions from assistive tech; see ChatAnnouncer. */}
          <AnnouncerRegions />
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

/**
 * The side panel where the window has the room (panel-width.ts). Collapsed, it stays mounted and
 * `hidden`, so the socket, the drafts and the transcript survive while nothing in it can take
 * focus or be read; the page's ChatAnnouncer keeps announcing, and the header's Chat button
 * expands it.
 */
function DockedPanel() {
  const width = useAtomValue(panelWidthAtom);
  const collapsed = useAtomValue(chatCollapsedAtom);
  const ref = useRef<HTMLElement>(null);
  useCollapseFocus(ref, collapsed);
  return (
    <aside
      ref={ref}
      id={CHAT_PANEL_ID}
      aria-label="Chat"
      className="chat-panel"
      hidden={collapsed}
      data-docked=""
      style={{ ...PANEL_VARS, "--chat-preferred": `${width}rem` } as CSSProperties}
    >
      <ResizeHandle />
      <PanelBody sheet={false} />
    </aside>
  );
}

export function ChatPanel() {
  const store = useStore();
  useChatSocket(store);
  useAttention();
  const desktop = useMediaQuery(DESKTOP);
  useRoomPanel(desktop);
  return (
    <>
      <ScreenSync />
      {desktop ? <DockedPanel /> : <ChatSheet />}
    </>
  );
}
