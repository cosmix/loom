import { useAtomValue, useStore } from "jotai/react";
import { X } from "lucide-react";
import {
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
} from "react";
import { createPortal } from "react-dom";
import { useLocation, useNavigate, useNavigationType } from "react-router";

import { pageKeyOfPath } from "@/plan/api/page-key";
import { getPlanSocket } from "@/plan/api/socket";
import { snapshotAtom } from "@/plan/chat/model";
import { roomListsAtom, selectRoomAtom } from "@/plan/chat/room-model";
import { isKnownRoom } from "@/plan/chat/room-panel-state";
import { screenAtom } from "@/plan/chat/screen";
import { panelSessionAtom } from "@/plan/chat/session-home";
import { chatCollapsedAtom, chatSheetOpenAtom, DESKTOP, revealChat } from "@/plan/chat/sheet-state";
import { clearedChatAtom } from "@/plan/chat/shown-session";
import { Untrusted } from "@/plan/chat/visible-controls";
import { planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import type { Store } from "@/state/store";

import { FollowConcept } from "./follow-concept";
import { watchFollowInput } from "./follow-input";
import { useFollowPublisher } from "./follow-publish";
import { applyAnchor, loadEditorLookup, watchReadingRoot } from "./follow-scroll";
import { readView, viewRoute, type FollowView } from "./follow-wire";
import {
  followMoveAtom,
  followTargetAtom,
  personColour,
  presenceByFeatureAtom,
  sendPresence,
} from "./presence-atoms";
import { presenceName } from "./presence-card";

import "./follow.css";

type Received = { target: string; feature: string; view: FollowView };
type Navigation = { id: number; route: string; editor: boolean };

let navigationId = 0;

function stopFollowing(store: Store, hadTarget = false): boolean {
  if (!store.get(followTargetAtom) && !hadTarget) return false;
  store.set(followTargetAtom, null);
  sendPresence(store, { type: "live_presence", command: "follow", target: null });
  return true;
}

/** Whether this tab shows `chat` as its own solo session or kickoff, rather than as a room. */
function showsSession(store: Store, chat: string): boolean {
  return store.get(selectRoomAtom) === null && store.get(panelSessionAtom)?.id === chat;
}

/**
 * A hosted view names a room, or the leader's kickoff or solo session. Only an id the feature
 * lists as a room is selected; the room list landing reruns the mirror, so a room not listed yet
 * is taken then. Any other id is a session: shown when this tab shows the same one, else the
 * selection stays as it is. The route's screen closes the previous feature's room when it lands,
 * so a room is taken only once the screen is this feature's.
 */
function applyHostedChat(store: Store, chat: string, feature: string) {
  if (!showsSession(store, chat) && isKnownRoom(store, feature, chat)) {
    if (store.get(screenAtom)?.feature !== feature) return;
    revealChat(store);
    store.set(selectRoomAtom, chat);
  } else if (store.get(panelSessionAtom)?.id === chat) {
    revealChat(store);
  }
}

function applyChat(store: Store, chat: string | null, feature: string) {
  // The dock can show the current or most recently concluded session supplied by this tab's feed.
  if (chat && store.get(clearedChatAtom) === chat) {
    const { session, previous } = store.get(snapshotAtom);
    if (!session && previous?.session.id === chat && previous.session.feature === feature) {
      store.set(clearedChatAtom, null);
    }
  }
  const hosted = store.get(serverInfoAtom)?.hosted != null;
  if (chat && hosted) {
    applyHostedChat(store, chat, feature);
    return;
  }
  if (chat && store.get(panelSessionAtom)?.id === chat) {
    revealChat(store);
  } else {
    if (hosted) store.set(selectRoomAtom, null);
    if (window.matchMedia(DESKTOP).matches) {
      if (!store.get(chatCollapsedAtom)) store.set(chatCollapsedAtom, true);
    } else if (store.get(chatSheetOpenAtom)) {
      store.set(chatSheetOpenAtom, false);
    }
  }
}

function useChatMirror(
  store: Store,
  target: string | null,
  view: FollowView | null,
  feature: string | null,
) {
  const sessionId = useAtomValue(panelSessionAtom)?.id;
  const room = useAtomValue(selectRoomAtom);
  const lists = useAtomValue(roomListsAtom);
  const screenFeature = useAtomValue(screenAtom)?.feature;
  const syncing = useRef(false);
  useLayoutEffect(() => {
    if (!target || !view || !feature || store.get(followTargetAtom) !== target) return;
    syncing.current = true;
    try {
      applyChat(store, view.chat, feature);
    } finally {
      syncing.current = false;
    }
  }, [feature, lists, room, screenFeature, sessionId, store, target, view]);
  useLayoutEffect(() => {
    if (!target) return;
    const onChange = () => {
      if (!syncing.current) stopFollowing(store);
    };
    return store.sub(chatSheetOpenAtom, onChange);
  }, [store, target]);
}

/**
 * Scrolls to the followed view's anchor once the page can show it, and again whenever the reading
 * root changes under it until the next view (cited pages and runs load after the first apply and
 * move the text). The editor scrolls itself as its document loads, so it is applied once.
 */
function useAnchorMirror(store: Store, target: string | null, view: FollowView | null) {
  useLayoutEffect(() => {
    if (!target || !view) return;
    const { anchor, editor } = view;
    let active = true;
    let frame = 0;
    let editorReady = !editor;
    const schedule = () => {
      if (!active || !editorReady || frame) return;
      frame = requestAnimationFrame(() => {
        frame = 0;
        if (store.get(followTargetAtom) === target && applyAnchor(anchor, editor) && editor) {
          stopWatching();
        }
      });
    };
    const stopWatching = watchReadingRoot(editor, schedule);
    if (editor) {
      void loadEditorLookup().then(
        () => {
          editorReady = true;
          schedule();
        },
        () => undefined,
      );
    }
    schedule();
    return () => {
      active = false;
      stopWatching();
      cancelAnimationFrame(frame);
    };
  }, [store, target, view]);
}

function featureRoot(feature: string): string {
  return `/f/${encodeURIComponent(feature)}`;
}

function inFeature(pathname: string, feature: string): boolean {
  const root = featureRoot(feature);
  return pathname === root || pathname.startsWith(root + "/");
}

/**
 * The feature a server follow move took this tab to, when a replacing navigation lands in it.
 * The follow carries over the move and any redirect the feature's routes answer it with,
 * whether or not the presence list that resumes the follow has landed yet; a user's own
 * navigation pushes, and ends it.
 */
function movedInto(pathname: string, features: (string | null | undefined)[]) {
  return features.find((feature) => feature != null && inFeature(pathname, feature)) ?? undefined;
}

/** Sorts each location change into a followed view landing, a carried move, or a stop. */
function useArrivals(store: Store, target: string | null, href: string) {
  const location = useLocation();
  const navigationType = useNavigationType();
  const previous = useRef(location.key);
  const pending = useRef<Navigation | null>(null);
  const lastApplied = useRef<Navigation | null>(null);
  // The feature a follow move took this tab to, until the first followed view lands there.
  const carried = useRef<string | null>(null);

  useLayoutEffect(() => {
    if (location.key === previous.current) return;
    previous.current = location.key;
    const replaced = navigationType === "REPLACE";
    const move = store.get(followMoveAtom)?.feature;
    const into = replaced ? movedInto(location.pathname, [move, carried.current]) : undefined;
    if (
      replaced &&
      pending.current &&
      pending.current.id === location.state?.followView &&
      pending.current.route === href
    ) {
      lastApplied.current = pending.current;
      carried.current = null;
    } else if (into !== undefined) {
      lastApplied.current = null;
      carried.current = into;
    } else {
      lastApplied.current = null;
      carried.current = null;
      // A feature change can clear the atom before this layout effect sees the new route.
      stopFollowing(store, target !== null);
    }
    pending.current = null;
  }, [href, location.key, location.pathname, location.state, navigationType, store, target]);

  return { pending, lastApplied };
}

function useFollowNavigation(store: Store, view: FollowView | null, target: string | null) {
  const location = useLocation();
  const navigate = useNavigate();
  const href = viewRoute(location, new URLSearchParams(location.search).get("edit") === "1");
  const { pending, lastApplied } = useArrivals(store, target, href);

  useLayoutEffect(() => {
    if (store.get(followTargetAtom) === null) {
      if (lastApplied.current?.editor && lastApplied.current.id === location.state?.followView) {
        lastApplied.current = null;
        void navigate(viewRoute(location), { replace: true });
      }
      return;
    }
    if (!view || store.get(followTargetAtom) !== target) return;
    const destination = viewRoute(new URL(view.route, window.location.origin), view.editor);
    if (destination === href || destination === pending.current?.route) return;
    const next = { id: ++navigationId, route: destination, editor: view.editor };
    pending.current = next;
    void navigate(destination, { replace: true, state: { followView: next.id } });
  }, [href, lastApplied, location, navigate, pending, store, target, view]);

  return view &&
    view.route === viewRoute(location) &&
    view.editor === (new URLSearchParams(location.search).get("edit") === "1")
    ? view
    : null;
}

/** Takes the follower along when the followed person's tab moves to another feature. */
function useFollowMove(target: string | null) {
  const move = useAtomValue(followMoveAtom);
  const { pathname } = useLocation();
  const navigate = useNavigate();
  useLayoutEffect(() => {
    if (!move || move.target !== target || inFeature(pathname, move.feature)) return;
    void navigate(featureRoot(move.feature), { replace: true });
  }, [move, navigate, pathname, target]);
}

function FollowBanner({ name, colour, stop }: { name: string; colour: string; stop: () => void }) {
  const sheetOpen = useAtomValue(chatSheetOpenAtom);
  const [sheet, setSheet] = useState<Element | null>(null);
  useLayoutEffect(() => {
    if (!sheetOpen) {
      setSheet(null);
      return;
    }
    const refresh = () => setSheet(document.querySelector(".chat-sheet"));
    const observer = new MutationObserver(refresh);
    observer.observe(document.body, { childList: true, subtree: true });
    refresh();
    return () => observer.disconnect();
  }, [sheetOpen]);

  const banner = (
    <div className="live-follow" style={{ "--follow-colour": colour } as CSSProperties}>
      <span role="status" aria-live="polite">
        Following <Untrusted text={name} />
      </span>
      <button type="button" className="live-presence-control" onClick={stop}>
        <X size={14} aria-hidden="true" />
        Stop
      </button>
    </div>
  );
  return sheetOpen && sheet ? createPortal(banner, sheet) : banner;
}

/** What a tab that follows someone shows: the banner, and the concept runs the leader has open. */
export type FollowShown = {
  feature: string;
  target: string;
  name: string;
  pageKey: string | null;
  open: FollowView["open"];
  stop: () => void;
};

/**
 * Receives the followed person's views and applies them to this tab, and publishes this tab's
 * view to its own followers. A mount owns the follow for as long as it lives, so it belongs where
 * a layout change cannot remount it; what it shows is `FollowShown`, drawn by `FollowOverlay`.
 */
export function useFollowController(feature: string | null): FollowShown | null {
  const store = useStore();
  const fallback = useAtomValue(planSocketAtom);
  const socket = getPlanSocket(store) ?? fallback;
  const location = useLocation();
  const target = useAtomValue(followTargetAtom);
  const presence = useAtomValue(presenceByFeatureAtom);
  const [received, setReceived] = useState<Received | null>(null);

  const receive = useEffectEvent((frame: ArrayBuffer) => {
    const following = store.get(followTargetAtom);
    if (!following || !feature) return;
    const decoded = readView(frame, feature);
    if (!decoded) return;
    const entries = store.get(presenceByFeatureAtom).get(feature);
    if (entries?.find((entry) => entry.slot === decoded.slot)?.person === following) {
      setReceived({ target: following, feature, view: decoded.view });
    }
  });
  useEffect(() => socket?.onBinary(receive), [socket]);
  useLayoutEffect(() => store.sub(followTargetAtom, () => setReceived(null)), [store]);
  useLayoutEffect(() => {
    if (!target) return;
    return watchFollowInput(() => stopFollowing(store));
  }, [store, target]);

  const view = useFollowNavigation(
    store,
    received?.target === target && received.feature === feature ? received.view : null,
    target,
  );
  useFollowMove(target);
  useFollowPublisher(store, feature ? socket : null, location);
  useChatMirror(store, target, view, feature);
  useAnchorMirror(store, target, view);

  if (!target || !feature) return null;
  const entry = presence.get(feature)?.find(({ person }) => person === target);
  return {
    feature,
    target,
    name: entry ? presenceName(entry) : target,
    pageKey: view?.mode === "concept" ? pageKeyOfPath(location.pathname) : null,
    open: view?.open,
    stop: () => stopFollowing(store),
  };
}

export function FollowOverlay({ shown }: { shown: FollowShown | null }) {
  const store = useStore();
  if (!shown) return null;
  const { feature, target, pageKey, open } = shown;
  return (
    <>
      {pageKey && open && (
        <FollowConcept pageKey={pageKey} store={store} target={target} open={open} />
      )}
      <FollowBanner name={shown.name} colour={personColour(feature, target)} stop={shown.stop} />
    </>
  );
}

// `ownId` is accepted for the frozen contract test, which still passes it; the banner takes the
// followed person's colour, so nothing here reads it.
export function FollowController({ feature }: { feature: string | null; ownId?: string }) {
  return <FollowOverlay shown={useFollowController(feature)} />;
}
