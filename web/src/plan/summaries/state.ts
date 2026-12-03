import { useAtomValue, useStore } from "jotai/react";
import { atom, type Atom, type PrimitiveAtom } from "jotai/vanilla";
import { useCallback, useEffect, useRef } from "react";

import { apiGet, apiPost } from "@/plan/api/client";
import type { ServerInfo } from "@/plan/api/schema";
import {
  summaryPanelSchema,
  type SummaryPanel,
  type SummaryQuestion,
} from "@/plan/api/schema-summaries";
import type { connectPlanSocket } from "@/plan/api/socket";
import { canAuthorAtom, planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import type { Store } from "@/state/store";

export type PanelLoad =
  | { status: "loading" }
  | { status: "error"; message: string }
  | { status: "ready"; panel: SummaryPanel };

export const panelLoadAtom: PrimitiveAtom<PanelLoad> = atom<PanelLoad>({ status: "loading" });
export const summaryPanelAtom: Atom<SummaryPanel | null> = atom((get) => {
  const load = get(panelLoadAtom);
  return load.status === "ready" ? load.panel : null;
});
export const summaryQuestionAtom: Atom<SummaryQuestion | null> = atom(
  (get) => get(summaryPanelAtom)?.question ?? null,
);
// Counts socket pushes that write the panel. An HTTP response (seed GET, action POST) that started
// before a push is older than it, so it must not overwrite what the push set. Only deltas are
// compared, so a single module-level counter is enough as long as one live feed runs per page; two
// feeds writing different stores would count each other's pushes and drop fresh HTTP responses.
let panelPushes = 0;

/** Whether an HTTP panel that started at `pushesAtStart` is older than a push already shown. */
function supersededByPush(store: Store, pushesAtStart: number): boolean {
  return panelPushes !== pushesAtStart && store.get(panelLoadAtom).status === "ready";
}

function subscribeSummaryFeed(
  store: Store,
  socket: ReturnType<typeof connectPlanSocket> | null,
  reload: () => void,
): () => void {
  if (!socket) return () => {};
  const unsubscribes = [
    socket.subscribe("summary_panel", ({ type: _type, ...panel }) => {
      ++panelPushes;
      store.set(panelLoadAtom, { status: "ready", panel });
    }),
    socket.subscribe("summary_question", ({ type: _type, ...question }) => {
      ++panelPushes;
      store.set(panelLoadAtom, (load) =>
        load.status === "ready" ? { ...load, panel: { ...load.panel, question } } : load,
      );
    }),
    socket.subscribe("summary_question_closed", ({ id }) => {
      // Counted even when `id` matches no open question. Harmless: the server follows every question
      // message with a panel publish (loom/src/plan_server/summaries/rebuilds/publish.rs:83), which
      // supersedes the HTTP response anyway.
      ++panelPushes;
      store.set(panelLoadAtom, (load) =>
        load.status === "ready" && load.panel.question?.id === id
          ? { ...load, panel: { ...load.panel, question: null } }
          : load,
      );
    }),
    socket.onResync(reload),
  ];
  return () => unsubscribes.forEach((unsubscribe) => unsubscribe());
}

export function useSummaryFeed(): { load: PanelLoad; reload: () => void } {
  const store = useStore();
  const load = useAtomValue(panelLoadAtom);
  const socket = useAtomValue(planSocketAtom);
  const mounted = useRef(false);
  const request = useRef(0);
  const reload = useCallback(() => {
    if (!mounted.current) return;
    const currentRequest = ++request.current;
    store.set(panelLoadAtom, (current) =>
      current.status === "ready" ? current : { status: "loading" },
    );
    const pushesAtStart = panelPushes;
    void apiGet("/api/summaries/panel", summaryPanelSchema).then((result) => {
      if (!mounted.current || request.current !== currentRequest) return;
      if (supersededByPush(store, pushesAtStart)) return;
      store.set(
        panelLoadAtom,
        result.ok
          ? { status: "ready", panel: result.value }
          : { status: "error", message: result.message },
      );
    });
  }, [store]);

  useEffect(() => {
    mounted.current = true;
    const unsubscribe = subscribeSummaryFeed(store, socket, reload);
    reload();
    return () => {
      mounted.current = false;
      ++request.current;
      unsubscribe();
    };
  }, [store, socket, reload]);

  return { load, reload };
}

/**
 * The reload of the feed the shell runs. A Retry button anywhere reads it from here, so it can
 * trigger a reload without starting a second feed. Wrapped in an object because a bare function
 * handed to `set` would be read as an updater.
 */
export const summaryReloadAtom: PrimitiveAtom<{ reload: () => void }> = atom({
  reload: () => {},
});

/**
 * Runs the one summary feed for the planner: the footer's limits and the activity pill both read
 * `panelLoadAtom`, which this keeps filled. Mounted by the shell while it is signed in.
 */
export function SummaryFeedHost(): null {
  const store = useStore();
  const { reload } = useSummaryFeed();
  useEffect(() => {
    store.set(summaryReloadAtom, { reload });
  }, [store, reload]);
  return null;
}

export type SummaryActions = {
  rebuild(ids: string[]): Promise<string | null>;
  answer(questionId: string, rebuild: boolean): Promise<string | null>;
  release(ids: string[]): Promise<string | null>;
};

async function postPanel(store: Store, path: string, body: unknown): Promise<string | null> {
  const pushesAtStart = panelPushes;
  const result = await apiPost(path, body, summaryPanelSchema, { contentType: "json" });
  if (!result.ok) return result.message;
  if (supersededByPush(store, pushesAtStart)) return null;
  store.set(panelLoadAtom, { status: "ready", panel: result.value });
  return null;
}

export function useSummaryActions(): SummaryActions {
  const store = useStore();
  return {
    rebuild: (ids) => postPanel(store, "/api/summaries/rebuild", { ids }),
    answer: (question, rebuild) => postPanel(store, "/api/summaries/answer", { question, rebuild }),
    release: (ids) => postPanel(store, "/api/summaries/release", { ids }),
  };
}

const autoRebuildSaveAtom = atom<{
  server: ServerInfo;
  enabled: boolean;
  saving: boolean;
  error: string | null;
} | null>(null);

const autoRebuildViewAtom = atom((get) => {
  const server = get(serverInfoAtom);
  const save = get(autoRebuildSaveAtom);
  // Every hello replaces the server snapshot, even when the configured value is the same.
  const current = save?.server === server ? save : null;
  const hosted = server?.hosted != null;
  const saving = save?.saving ?? false;
  return {
    server,
    hosted,
    saving,
    disabled: server == null || hosted || saving || !get(canAuthorAtom),
    enabled: current?.enabled ?? server?.summaries_auto ?? true,
    error: current?.error ?? null,
  };
});

export function useSummaryAutoRebuildSetting() {
  const store = useStore();
  const { hosted, saving, disabled, enabled, error } = useAtomValue(autoRebuildViewAtom);

  async function toggle(): Promise<void> {
    const current = store.get(autoRebuildViewAtom);
    if (current.disabled || !current.server) return;

    const { server, enabled: previousEnabled } = current;
    const nextEnabled = !previousEnabled;
    store.set(autoRebuildSaveAtom, { server, enabled: previousEnabled, saving: true, error: null });
    const saveError = await postPanel(store, "/api/summaries/auto", { enabled: nextEnabled });
    store.set(autoRebuildSaveAtom, {
      server,
      enabled: saveError === null ? nextEnabled : previousEnabled,
      saving: false,
      error: saveError,
    });
  }

  return { hosted, saving, disabled, enabled, error, toggle };
}
