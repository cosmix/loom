import { useAtomValue, useStore } from "jotai/react";
import { atom } from "jotai/vanilla";
import { selectAtom } from "jotai/vanilla/utils";
import { useEffect, useMemo, useReducer, useState } from "react";

import type { ReviewPanelView, ReviewsMessage } from "@/plan/api/schema-reviews";
import { connectionEpochAtom } from "@/plan/state/atoms";
import type { Store } from "@/state/store";

import { fetchReviewPanel } from "./api";

const panelsAtom = atom<ReadonlyMap<string, ReviewPanelView>>(new Map());

function panelKey(feature: string, path: string) {
  return JSON.stringify([feature, path]);
}

const storeReviewPanelAtom = atom(
  null,
  (get, set, feature: string, path: string, panel: ReviewPanelView) => {
    if (path !== panel.doc_path) return;
    const panels = new Map(get(panelsAtom));
    panels.set(panelKey(feature, path), panel);
    set(panelsAtom, panels);
  },
);

export const applyReviewsMessageAtom = atom(null, (_get, set, message: ReviewsMessage) => {
  set(storeReviewPanelAtom, message.feature, message.doc_path, message.panel);
});

export function reviewPanelIn(store: Store, feature: string, path: string) {
  return store.get(panelsAtom).get(panelKey(feature, path));
}

/** A response already overtaken by a socket update must not replace the newer panel. */
export function keepReviewPanel(
  store: Store,
  feature: string,
  path: string,
  before: ReviewPanelView | undefined,
  panel: ReviewPanelView,
) {
  if (reviewPanelIn(store, feature, path) !== before || panel.doc_path !== path) return false;
  store.set(storeReviewPanelAtom, feature, path, panel);
  return true;
}

export function useReviewPanel(feature: string, path: string, read: boolean) {
  const store = useStore();
  const panelAtom = useMemo(
    () => selectAtom(panelsAtom, (panels) => panels.get(panelKey(feature, path))),
    [feature, path],
  );
  const panel = useAtomValue(panelAtom);
  const epoch = useAtomValue(connectionEpochAtom);
  const [attempt, refresh] = useReducer((current: number) => current + 1, 0);
  const [error, setError] = useState<{ message: string; before?: ReviewPanelView }>();
  useEffect(() => {
    if (!read) return;
    const controller = new AbortController();
    const before = reviewPanelIn(store, feature, path);
    setError(undefined);
    void fetchReviewPanel(feature, path, controller.signal).then((result) => {
      if (controller.signal.aborted) return;
      if (result.ok) keepReviewPanel(store, feature, path, before, result.value);
      else setError({ message: result.message, before });
    });
    return () => controller.abort();
  }, [store, feature, path, read, epoch, attempt]);
  return { panel, error: error?.before === panel ? error?.message : undefined, refresh };
}
