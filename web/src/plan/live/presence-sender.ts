import { useAtomValue, useStore } from "jotai/react";
import { useEffect, useEffectEvent, useLayoutEffect, useRef, useState } from "react";
import { useLocation } from "react-router";

import type { LiveLocation, PresenceCommand } from "@/plan/api/schema-live-presence";
import { getPlanSocket } from "@/plan/api/socket";
import { openChatIdAtom } from "@/plan/chat/room-panel-state";
import { panelSessionAtom } from "@/plan/chat/session-home";
import { chatCollapsedAtom, chatSheetOpenAtom } from "@/plan/chat/sheet-state";
import { viewedOfPath, type ViewedDocument } from "@/plan/chat/viewed-document";
import { docRel } from "@/plan/files/address";
import { featuresAtom, planSocketAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";
import type { Store } from "@/state/store";

import {
  anchorsByFeatureAtom,
  followTargetAtom,
  pendingFollowAtom,
  presenceByFeatureAtom,
  presenceRouteFeatureAtom,
  shareMyPointerAtom,
} from "./presence-atoms";
import { pointerRegistry } from "./pointer-receive";

const INPUT_INTERVAL = 30_000;
const INPUT_EVENTS = ["keydown", "pointerdown", "pointermove", "wheel", "input"] as const;
const CHAT_PANEL = "aside.chat-panel";
const EDITOR = "[data-edit-mode]";

export function sendPresence(store: Store, command: PresenceCommand): boolean {
  if (!store.get(serverInfoAtom)?.hosted) return false;
  const socket = getPlanSocket(store) ?? store.get(planSocketAtom);
  const sent = socket?.send(command) ?? false;
  if (sent && command.type === "live_presence" && command.command === "follow") {
    store.set(pendingFollowAtom, { target: command.target });
  }
  return sent;
}

function pageLabel(pathname: string): string {
  if (pathname.startsWith("/files")) return "Files";
  switch (pathname.split("/")[3]) {
    case "vision":
      return "Vision";
    case "engineering":
    case "metaplan":
    case "run":
      return "Plans";
    case "coverage":
      return "Coverage";
    case "findings":
      return "Findings";
    default:
      return "Product overview";
  }
}

function documentLocation(
  viewed: ViewedDocument,
  pathname: string,
  editing: boolean,
): LiveLocation {
  if (viewed.path === null || viewed.kind === "product-overview") {
    return { kind: "page", label: viewed.name || pageLabel(pathname) };
  }
  const path = docRel(viewed.path);
  return viewed.kind === "file"
    ? { kind: "document", path, editing }
    : { kind: "document", path, editing: false, summary: true };
}

function useEditing(enabled: boolean, pathname: string) {
  const [editing, setEditing] = useState(false);
  useLayoutEffect(() => {
    if (!enabled) return;
    const main = document.querySelector("main");
    let activeEditor = main?.querySelector(EDITOR);
    setEditing(activeEditor != null);
    if (!main) return;
    // The lazy editor mounts within the same route, and has no shared editing atom.
    const refresh = () => {
      if (activeEditor?.isConnected) return;
      activeEditor = main.querySelector(EDITOR);
      setEditing(activeEditor !== null);
    };
    const observer = new MutationObserver(refresh);
    observer.observe(main, { childList: true, subtree: true });
    return () => observer.disconnect();
  }, [enabled, pathname]);
  return editing;
}

function useChatPanel(enabled: boolean, pathname: string) {
  const [panel, setPanel] = useState<Element | null>(null);
  useLayoutEffect(() => {
    if (!enabled) return;
    const select = (target: EventTarget | null) => {
      setPanel(target instanceof Element ? target.closest(CHAT_PANEL) : null);
    };
    const onInteraction = (event: Event) => select(event.target);
    select(document.activeElement);
    document.addEventListener("focusin", onInteraction, true);
    document.addEventListener("pointerdown", onInteraction, true);
    return () => {
      document.removeEventListener("focusin", onInteraction, true);
      document.removeEventListener("pointerdown", onInteraction, true);
    };
  }, [enabled, pathname]);
  return panel;
}

function useChatTitle(panel: Element | null): string {
  const [title, setTitle] = useState("");
  useLayoutEffect(() => {
    const heading = panel?.querySelector<HTMLElement>("[data-chat-heading]");
    setTitle(heading?.title ?? "");
    if (!heading) return;
    const observer = new MutationObserver(() => setTitle(heading.title));
    observer.observe(heading, { attributeFilter: ["title"] });
    return () => observer.disconnect();
  }, [panel]);
  return title;
}

type CurrentPlace = { route: string; location: LiveLocation };
type Socket = NonNullable<ReturnType<typeof getPlanSocket>>;

/**
 * Reports input at most every `INPUT_INTERVAL`, which marks the tab as the one in use: the server
 * relays followers the view of that tab only. So the first input after the window lost focus, as
 * a wheel over a window beside the focused one, is reported at once, and so is a join while the
 * window has focus (`claim`), or a reconnecting idle tab could take the view from it.
 */
function watchInput(store: Store, feature: string, publish: (input?: boolean) => boolean) {
  let lastSent = -Infinity;
  let claimed = false;
  const presence = watchAway(store, feature);
  const reportInput = (now: number) => {
    if (!publish(true)) return false;
    lastSent = now;
    presence.returned = presence.away;
    claimed = true;
    return true;
  };
  const onInput = (event: Event) => {
    if (document.hidden) return;
    const now = Date.now();
    // Moving the mouse across a window is no sign of using it.
    const claim = !claimed && event.type !== "pointermove";
    const returning = presence.away && !presence.returned;
    if (!claim && now - lastSent < INPUT_INTERVAL && !returning) return;
    reportInput(now);
  };
  const onFocus = (event: FocusEvent) => {
    if (event.target === event.currentTarget && !document.hidden) reportInput(Date.now());
  };
  const onBlur = (event: FocusEvent) => {
    if (event.target === event.currentTarget) claimed = false;
  };
  const onVisibility = () => {
    if (!document.hidden) return reportInput(Date.now());
    claimed = false;
    publish();
  };
  const listening = new AbortController();
  const options = { capture: true, signal: listening.signal };
  // Promote this tab before the follow publisher can send a view from it.
  window.addEventListener("focus", onFocus, options);
  window.addEventListener("blur", onBlur, options);
  document.addEventListener("visibilitychange", onVisibility, options);
  for (const event of INPUT_EVENTS) {
    window.addEventListener(event, onInput, { ...options, passive: true });
  }
  return {
    claim: () => !document.hidden && document.hasFocus() && reportInput(Date.now()),
    dispose() {
      presence.off();
      listening.abort();
    },
  };
}

/** Whether the server shows this tab's person away, and whether input since has said they are back. */
function watchAway(store: Store, feature: string) {
  const state = { away: false, returned: false, off: () => {} };
  const read = () => {
    const person = store.get(youAtom)?.person?.id ?? store.get(serverInfoAtom)?.you.person?.id;
    const entries = store.get(presenceByFeatureAtom).get(feature);
    state.away = entries?.find((entry) => entry.person === person)?.away ?? false;
    if (!state.away) state.returned = false;
  };
  read();
  state.off = store.sub(presenceByFeatureAtom, read);
  return state;
}

function replayFollow(store: Store): void {
  sendPresence(store, {
    type: "live_presence",
    command: "follow",
    target: store.get(followTargetAtom),
  });
}

function publishShare(store: Store): void {
  sendPresence(store, {
    type: "live_presence",
    command: "share_pointer",
    on: store.get(shareMyPointerAtom),
  });
}

function attachSender(
  store: Store,
  feature: string,
  socket: Socket,
  place: () => CurrentPlace,
  onJoined: () => void,
) {
  // Receive pointers from the first `here` on, so a replayed pointer that lands before any
  // overlay mounts is kept for it.
  pointerRegistry(store, socket);
  let lastHere: string | undefined;
  const publish = (input = false) => {
    const { route, location } = place();
    const hidden = document.hidden;
    const key = JSON.stringify([route, location, hidden]);
    if (!input && key === lastHere) return true;
    const joined = lastHere !== undefined;
    const sent = sendPresence(store, {
      type: "live_presence",
      command: "here",
      feature,
      location,
      hidden,
      input,
    });
    if (!sent) return false;
    lastHere = key;
    onJoined();
    if (!joined) publishShare(store);
    return true;
  };
  const input = watchInput(store, feature, publish);
  // A join from the focused window is input: it is the tab in use.
  const update = () => (lastHere === undefined && input.claim()) || publish();
  const offRepublish = watchRepublish(store, socket, update, {
    joined: () => lastHere !== undefined,
    forget: () => {
      lastHere = undefined;
    },
  });
  return {
    publish: update,
    dispose() {
      input.dispose();
      offRepublish();
    },
  };
}

/**
 * Sends the pointer preference again when it changes after the join, and `here` again on the
 * server's `hello` and after a resync (which forgets the join and replays the follow).
 */
function watchRepublish(
  store: Store,
  socket: Socket,
  update: () => boolean,
  join: { joined: () => boolean; forget: () => void },
) {
  const offShare = store.sub(shareMyPointerAtom, () => {
    if (join.joined()) publishShare(store);
  });
  const offHello = socket.subscribe("hello", update);
  const offResync = socket.onResync(() => {
    store.set(anchorsByFeatureAtom, new Map());
    join.forget();
    if (update()) replayFollow(store);
  });
  return () => {
    offShare();
    offHello();
    offResync();
  };
}

/**
 * Sends `leave` once the tab leaves features altogether. A switch between features sends only
 * the new `here`: the server moves the tab, which is what takes its followers along, while a
 * `leave` first would end the membership the move starts from.
 */
function useLeaveOnExit(store: Store, active: boolean, socket: Socket | null) {
  const joined = useRef(false);
  useEffect(() => {
    if (!active || !socket) return;
    return () => {
      if (joined.current && store.get(serverInfoAtom)?.hosted) {
        socket.send({ type: "live_presence", command: "leave" });
      }
      joined.current = false;
    };
  }, [store, active, socket]);
  return joined;
}

function useCurrentPlace(feature: string | null): CurrentPlace {
  const route = useLocation();
  const { pathname } = route;
  const checklist = useAtomValue(featuresAtom).find((item) => item.feature === feature) ?? null;
  const viewed = viewedOfPath(pathname, checklist);
  const editing = useEditing(feature !== null && viewed.kind === "file", pathname);
  const panel = useChatPanel(feature !== null, pathname);
  const chat = useAtomValue(panelSessionAtom);
  const chatId = useAtomValue(openChatIdAtom);
  const title = useChatTitle(panel);
  const collapsed = useAtomValue(chatCollapsedAtom);
  const sheetOpen = useAtomValue(chatSheetOpenAtom);
  const inSheet = panel?.closest(".chat-sheet") != null;
  const chatActive = panel?.isConnected && (inSheet ? sheetOpen : !collapsed);
  const where = documentLocation(viewed, pathname, editing);
  const open = chatActive && chat && chatId ? { id: chatId, name: title || chat.name } : null;
  return { route: route.key, location: withChat(where, open) };
}

/** A document keeps its place while the chat is open beside it; the chat alone is a place only without one. */
function withChat(where: LiveLocation, chat: { id: string; name: string } | null): LiveLocation {
  if (!chat) return where;
  return where.kind === "document" ? { ...where, chat } : { kind: "chat", ...chat };
}

/** Advertise this hosted tab's route, activity and pointer preference while it is in a feature. */
export function usePresenceSender(feature: string | null): void {
  const store = useStore();
  const hosted = useAtomValue(serverInfoAtom)?.hosted != null;
  const atomSocket = useAtomValue(planSocketAtom);
  const socket = getPlanSocket(store) ?? atomSocket;
  const currentFeature = hosted ? feature : null;
  const place = useCurrentPlace(currentFeature);
  const readPlace = useEffectEvent(() => place);
  const sender = useRef<ReturnType<typeof attachSender> | null>(null);
  const joined = useLeaveOnExit(store, currentFeature !== null, socket ?? null);

  useLayoutEffect(() => {
    if (hosted) store.set(presenceRouteFeatureAtom, currentFeature);
  }, [store, hosted, currentFeature]);

  useLayoutEffect(() => {
    if (!hosted) return;
    return () => store.set(presenceRouteFeatureAtom, null);
  }, [store, hosted]);

  useEffect(() => {
    if (currentFeature === null || !socket) return;
    const active = attachSender(
      store,
      currentFeature,
      socket,
      () => readPlace(),
      () => {
        joined.current = true;
      },
    );
    sender.current = active;
    return () => {
      sender.current = null;
      active.dispose();
    };
  }, [store, currentFeature, socket, joined]);

  useEffect(() => {
    sender.current?.publish();
  });
}
