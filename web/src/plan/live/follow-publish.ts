import { useEffect, useLayoutEffect, useRef } from "react";
import type { Location } from "react-router";

import { pageKeyOfPath } from "@/plan/api/page-key";
import type { connectPlanSocket } from "@/plan/api/socket";
import { panelSessionAtom } from "@/plan/chat/session-home";
import { chatCollapsedAtom, chatSheetOpenAtom, DESKTOP } from "@/plan/chat/sheet-state";
import { openRunsAtom } from "@/plan/concept/view-state";
import type { Store } from "@/state/store";

import { EDITOR, loadEditorLookup, readAnchor } from "./follow-scroll";
import { routeMode, viewFrame, viewRoute, type FollowView } from "./follow-wire";
import { followersAtom } from "./presence-atoms";

type Socket = ReturnType<typeof connectPlanSocket>;
const INTERVAL = 125;

function snapshot(store: Store, location: Location, desktop: boolean): FollowView {
  const pageKey = pageKeyOfPath(location.pathname);
  const chatOpen = desktop ? !store.get(chatCollapsedAtom) : store.get(chatSheetOpenAtom);
  return {
    route: viewRoute(location),
    mode: routeMode(location.pathname),
    editor: document.querySelector("main " + EDITOR) !== null,
    chat: chatOpen ? (store.get(panelSessionAtom)?.id ?? null) : null,
    anchor: readAnchor(),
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

  function publish() {
    timer = undefined;
    if (!canPublish(store)) return;
    const record = read();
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

function attachPublisher(store: Store, socket: Socket, read: () => Location) {
  const desktop = window.matchMedia(DESKTOP);
  const publisher = viewPublisher(store, socket, () => snapshot(store, read(), desktop.matches));
  let count = 0;
  let stopped = false;
  let observe: (() => void) | undefined;

  function demand() {
    if (stopped) return;
    const next = store.get(followersAtom).count;
    if (next > count || document.hidden) publisher.reset();
    count = next;
    if (canPublish(store)) {
      observe ??= observeView(store, desktop, publisher.change);
      publisher.change();
    } else {
      publisher.reset();
      observe?.();
      observe = undefined;
    }
  }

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
      stopped = true;
      publisher.reset();
      observe?.();
      unsubscribe();
      offResync();
      document.removeEventListener("visibilitychange", demand);
      window.removeEventListener("focus", onFocus);
    },
  };
}

function observeView(store: Store, desktop: MediaQueryList, change: () => void): () => void {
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
    store.sub(panelSessionAtom, change),
    store.sub(chatCollapsedAtom, change),
    store.sub(chatSheetOpenAtom, change),
  ];
  document.addEventListener("scroll", change, { capture: true, passive: true });
  window.addEventListener("resize", change);
  desktop.addEventListener?.("change", change);
  refresh();
  return () => {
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
