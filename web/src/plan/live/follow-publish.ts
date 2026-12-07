import { useEffect, useLayoutEffect, useRef } from "react";
import type { Location } from "react-router";

import { pageKeyOfPath } from "@/plan/api/page-key";
import type { connectPlanSocket } from "@/plan/api/socket";
import { openChatIdAtom } from "@/plan/chat/room-panel-state";
import { chatCollapsedAtom, chatSheetOpenAtom, DESKTOP } from "@/plan/chat/sheet-state";
import { openRunsAtom } from "@/plan/concept/view-state";
import type { Store } from "@/state/store";

import { EDITOR, loadEditorLookup, readViewSpan, type ViewPoint } from "./follow-scroll";
import { routeMode, viewFrame, viewRoute, type FollowView } from "./follow-wire";
import { followersAtom } from "./presence-atoms";

type Socket = ReturnType<typeof connectPlanSocket>;
const INTERVAL = 125;

type Pointer = { at: ViewPoint | null };

function snapshot(
  store: Store,
  location: Location,
  desktop: boolean,
  pointer: Pointer,
): FollowView {
  const pageKey = pageKeyOfPath(location.pathname);
  const chatOpen = desktop ? !store.get(chatCollapsedAtom) : store.get(chatSheetOpenAtom);
  return {
    route: viewRoute(location),
    mode: routeMode(location.pathname),
    editor: document.querySelector("main " + EDITOR) !== null,
    chat: chatOpen ? store.get(openChatIdAtom) : null,
    ...readViewSpan(pointer.at),
    open: pageKey
      ? store.get(openRunsAtom(pageKey)).map((run) => [run.sentenceId, run.parent])
      : undefined,
  };
}

function canPublish(store: Store): boolean {
  return store.get(followersAtom).count > 0 && !document.hidden;
}

function viewPublisher(store: Store, socket: Socket, read: () => FollowView) {
  let previous: string | null = null;
  let time = -Infinity;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let warned = false;

  function publish() {
    timer = undefined;
    if (!canPublish(store)) return;
    let record: FollowView;
    try {
      record = read();
    } catch (error) {
      // A DOM read that fails (a selection the page just changed) skips this tick; the next change
      // retries. A failure that repeats on every tick would otherwise leave followers on a stale
      // view with nothing to see, so the first one per session is logged.
      if (!warned) console.warn("follow view: reading the page failed", error);
      warned = true;
      return;
    }
    const json = JSON.stringify(record);
    if (json === previous) return;
    // Keep navigation and scroll working if an unusually large concept page fills the frame.
    const bytes = viewFrame(json) ?? viewFrame(JSON.stringify({ ...record, open: undefined }));
    if (!bytes) return;
    time = performance.now();
    if (socket.sendBinary(bytes)) previous = json;
  }

  return {
    change() {
      if (!canPublish(store) || timer !== undefined) return;
      const delay = INTERVAL - (performance.now() - time);
      if (delay <= 0) publish();
      else timer = setTimeout(publish, Math.ceil(delay));
    },
    reset() {
      previous = null;
      clearTimeout(timer);
      timer = undefined;
    },
  };
}

/**
 * Follows the followers' demand: while someone follows this tab and it shows, it watches the page
 * and publishes its view; otherwise it watches nothing.
 */
function viewDemand(
  store: Store,
  desktop: MediaQueryList,
  pointer: Pointer,
  publisher: ReturnType<typeof viewPublisher>,
) {
  let count = 0;
  let stopped = false;
  let observe: (() => void) | undefined;
  return {
    demand() {
      if (stopped) return;
      const next = store.get(followersAtom).count;
      if (next > count || document.hidden) publisher.reset();
      count = next;
      if (canPublish(store)) {
        observe ??= observeView(store, desktop, pointer, publisher.change);
        publisher.change();
      } else {
        publisher.reset();
        observe?.();
        observe = undefined;
      }
    },
    stop() {
      stopped = true;
      publisher.reset();
      observe?.();
    },
  };
}

function attachPublisher(store: Store, socket: Socket, read: () => Location) {
  const desktop = window.matchMedia(DESKTOP);
  const pointer: Pointer = { at: null };
  const publisher = viewPublisher(store, socket, () =>
    snapshot(store, read(), desktop.matches, pointer),
  );
  const { demand, stop } = viewDemand(store, desktop, pointer, publisher);

  function onFocus() {
    if (!canPublish(store)) return;
    publisher.reset();
    demand();
  }

  const unsubscribe = store.sub(followersAtom, demand);
  const offResync = socket.onResync(() => {
    publisher.reset();
    // The presence sender must rejoin the feature before the server will relay a view.
    queueMicrotask(demand);
  });
  document.addEventListener("visibilitychange", demand);
  window.addEventListener("focus", onFocus);
  demand();
  return {
    change: publisher.change,
    stop() {
      stop();
      unsubscribe();
      offResync();
      document.removeEventListener("visibilitychange", demand);
      window.removeEventListener("focus", onFocus);
    },
  };
}

/**
 * Keeps `pointer` at the mouse's last place in the window, for the line the leader points at; a
 * touch has no place between touches, and a mouse that left the window points at nothing.
 */
function trackPointer(pointer: Pointer, change: () => void, signal: AbortSignal) {
  const options = { capture: true, passive: true, signal };
  document.addEventListener(
    "pointermove",
    (event) => {
      pointer.at = event.pointerType === "touch" ? null : { x: event.clientX, y: event.clientY };
      change();
    },
    options,
  );
  const leave = () => {
    pointer.at = null;
    change();
  };
  document.documentElement.addEventListener("pointerleave", leave, { passive: true, signal });
  window.addEventListener("blur", leave, { signal });
  document.addEventListener("selectionchange", change, { signal });
}

function observeView(
  store: Store,
  desktop: MediaQueryList,
  pointer: Pointer,
  change: () => void,
): () => void {
  let editorLookup = false;
  function refresh() {
    if (!editorLookup && document.querySelector("main " + EDITOR)) {
      editorLookup = true;
      void loadEditorLookup().then(change, () => undefined);
    }
    change();
  }
  const main = document.querySelector("main");
  const mutations = new MutationObserver(refresh);
  if (main) mutations.observe(main, { childList: true, subtree: true, characterData: true });
  const subscriptions = [
    store.sub(openChatIdAtom, change),
    store.sub(chatCollapsedAtom, change),
    store.sub(chatSheetOpenAtom, change),
  ];
  document.addEventListener("scroll", change, { capture: true, passive: true });
  window.addEventListener("resize", change);
  desktop.addEventListener?.("change", change);
  const tracking = new AbortController();
  trackPointer(pointer, change, tracking.signal);
  refresh();
  return () => {
    tracking.abort();
    pointer.at = null;
    mutations.disconnect();
    for (const unsubscribe of subscriptions) unsubscribe();
    document.removeEventListener("scroll", change, true);
    window.removeEventListener("resize", change);
    desktop.removeEventListener?.("change", change);
  };
}

export function useFollowPublisher(store: Store, socket: Socket | null, location: Location) {
  const route = useRef(location);
  const publisher = useRef<ReturnType<typeof attachPublisher> | null>(null);
  useLayoutEffect(() => {
    route.current = location;
  }, [location]);
  useEffect(() => {
    if (!socket) return;
    const current = attachPublisher(store, socket, () => route.current);
    publisher.current = current;
    return () => {
      current.stop();
      publisher.current = null;
    };
  }, [store, socket]);
  useEffect(() => {
    publisher.current?.change();
    const key = pageKeyOfPath(location.pathname);
    if (!key || !socket) return;
    return store.sub(openRunsAtom(key), () => publisher.current?.change());
  }, [store, socket, location]);
}
