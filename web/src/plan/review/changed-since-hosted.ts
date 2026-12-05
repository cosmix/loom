import { atom, useAtomValue, useStore, type Atom } from "jotai";
import { useEffect, useRef, useState } from "react";

import { apiGet, apiPost, type ApiResult } from "@/plan/api/client";
import { inboxOkSchema, seenViewSchema, type SeenView } from "@/plan/api/schema-inbox";
import { fetchComparison, type ComparisonView } from "@/plan/history/api";
import { roleFeatureAtom } from "@/plan/members/role-atoms";
import { activeFeatureAtom, planSocketAtom, serverInfoAtom, youAtom } from "@/plan/state/atoms";
import type { Store } from "@/state/store";

import type { Change } from "./changed-since-parts";

const hostedProjectAtom = atom((get) => {
  const server = get(serverInfoAtom);
  return server?.hosted != null ? server.project_key : null;
});
const personAtom = atom((get) => get(youAtom)?.person?.id);
const seenFeatureAtom = atom<string | null>(null);

export type SeenScope = { feature: string; key: string };
export const hostedSeenScopeAtom = atom((get): SeenScope | null => {
  const project = get(hostedProjectAtom);
  const feature = get(seenFeatureAtom);
  const person = get(personAtom);
  return project && feature ? { feature, key: JSON.stringify([project, person, feature]) } : null;
});

export type HostedChange = SeenView["changed"][number] & Change;

type Load = { scope: SeenScope; changes: HostedChange[] | undefined; error?: string };
const loadAtom = atom<Load | null>(null);
export const hostedSeenListAtom = atom((get) => {
  const load = get(loadAtom);
  return load?.scope === get(hostedSeenScopeAtom) ? load : null;
});
const EMPTY: HostedChange[] = [];
export const hostedChangesAtom = atom((get) => get(hostedSeenListAtom)?.changes ?? EMPTY);
const requestAtom = atom<AbortController | null>(null);

function asChange(row: SeenView["changed"][number]): HostedChange {
  const change = row.to === null ? "removed" : row.from === null ? "added" : "changed";
  return { ...row, path: row.doc_path, change };
}

function seenUrl(feature: string, all = false) {
  return `/api/seen${all ? "/all" : ""}?${new URLSearchParams({ feature })}`;
}

function refreshHostedChanges(store: Store): void {
  store.get(requestAtom)?.abort();
  const scope = store.get(hostedSeenScopeAtom);
  if (!scope) return;
  const controller = new AbortController();
  store.set(requestAtom, controller);
  void apiGet(seenUrl(scope.feature), seenViewSchema, controller.signal).then((result) => {
    if (controller.signal.aborted || store.get(hostedSeenScopeAtom) !== scope) return;
    if (result.ok) {
      store.set(loadAtom, { scope, changes: result.value.changed.map(asChange) });
    } else {
      const changes = store.get(hostedSeenListAtom)?.changes;
      store.set(loadAtom, { scope, changes, error: result.message });
    }
  });
}

/** File and diff routes report their feature through the role context. Keep it on /changes. */
function watchFeature(store: Store) {
  store.set(seenFeatureAtom, store.get(roleFeatureAtom) ?? store.get(activeFeatureAtom));
  const offRole = store.sub(roleFeatureAtom, () => {
    const feature = store.get(roleFeatureAtom);
    if (feature) store.set(seenFeatureAtom, feature);
  });
  const offActive = store.sub(activeFeatureAtom, () =>
    store.set(seenFeatureAtom, store.get(activeFeatureAtom)),
  );
  return () => {
    offRole();
    offActive();
  };
}

/** One list per store, started by the shell even when the changed-since page is closed. */
export function watchHostedChanges(store: Store, changed: Atom<ReadonlyMap<string, number>>) {
  const offFeature = watchFeature(store);
  const revision = atom((get) => get(changed).get(get(seenFeatureAtom) ?? ""));
  const trigger = atom((get) => [get(hostedSeenScopeAtom), get(revision)]);
  const refresh = () => refreshHostedChanges(store);
  const attach = () => {
    const socket = store.get(planSocketAtom);
    const offDocs = socket?.subscribe("doc_changed", refresh);
    const offTree = socket?.subscribe("tree_changed", refresh);
    const offResync = socket?.onResync(refresh);
    return () => {
      offDocs?.();
      offTree?.();
      offResync?.();
    };
  };
  let detach = attach();
  const offSocket = store.sub(planSocketAtom, () => {
    detach();
    detach = attach();
    refresh();
  });
  const offTrigger = store.sub(trigger, refresh);
  refresh();
  return () => {
    offTrigger();
    offFeature();
    offSocket();
    detach();
    store.get(requestAtom)?.abort();
    store.set(loadAtom, null);
  };
}

type SeenTarget = { path: string; version: string | null };
const writeQueueAtom = atom<Promise<unknown>>(Promise.resolve());

function writeSeen(store: Store, scope: SeenScope, target?: SeenTarget, active = () => true) {
  // Serialize writes so a slow acknowledgment cannot overwrite a later Mark all seen.
  const write = store.get(writeQueueAtom).then(async () => {
    if (!active() || store.get(hostedSeenScopeAtom) !== scope) return;
    const url = target ? "/api/seen" : seenUrl(scope.feature, true);
    const body = target
      ? { feature: scope.feature, doc_path: target.path, version: target.version }
      : {};
    const reply = await apiPost(url, body, inboxOkSchema, { contentType: "json" });
    if (store.get(hostedSeenScopeAtom) !== scope) return;
    if (reply.ok) refreshHostedChanges(store);
    return reply;
  });
  store.set(writeQueueAtom, write);
  return write;
}

export function useHostedMarkAll(scope: SeenScope | null) {
  const store = useStore();
  const [state, setState] = useState({ pending: false, error: null as string | null });
  const busy = useRef(false);
  async function markAll(): Promise<void> {
    if (!scope || busy.current) return;
    busy.current = true;
    setState({ pending: true, error: null });
    const result = await writeSeen(store, scope);
    busy.current = false;
    if (result) setState({ pending: false, error: result.ok ? null : result.message });
  }
  return { ...state, markAll };
}

type DiffLoad = { change: HostedChange; result: ApiResult<ComparisonView> };

function useHostedComparison(change: HostedChange | null) {
  const [load, setLoad] = useState<DiffLoad | null>(null);
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    if (!change) return;
    const controller = new AbortController();
    const { path, from, to } = change;
    // A removal has no destination version. History can show its last seen text.
    const query = { from: from ?? to ?? undefined, to: to ?? "current" };
    void fetchComparison(path, query, controller.signal).then((result) => {
      if (!controller.signal.aborted) setLoad({ change, result });
    });
    return () => controller.abort();
  }, [change, attempt]);
  return {
    load: load?.change === change ? load : null,
    retry: () => {
      setLoad(null);
      setAttempt((n) => n + 1);
    },
  };
}

function useAcknowledgeDiff(scope: SeenScope | null, load: DiffLoad | null) {
  const store = useStore();
  const [mark, setMark] = useState<{ load: DiffLoad; error: string | null }>();
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    if (!scope || !load?.result.ok) return;
    const { change, result } = load;
    const version = change.to === null ? null : result.value.to;
    let active = true;
    // This effect runs after the comparison has rendered. Record exactly the version it showed.
    void writeSeen(store, scope, { path: change.path, version }, () => active).then((reply) => {
      if (active && reply) setMark({ load, error: reply.ok ? null : reply.message });
    });
    return () => {
      active = false;
    };
  }, [store, scope, load, attempt]);
  const current = mark?.load === load ? mark : undefined;
  return {
    saved: current?.error === null,
    error: current?.error,
    retry: () => {
      setMark(undefined);
      setAttempt((n) => n + 1);
    },
  };
}

export function useHostedDiff(scope: SeenScope | null, change: HostedChange | null) {
  const { load, retry } = useHostedComparison(change);
  const mark = useAcknowledgeDiff(scope, load);
  return { result: load?.result, retry, mark };
}

export function useHostedSeenList() {
  const store = useStore();
  return { load: useAtomValue(hostedSeenListAtom), retry: () => refreshHostedChanges(store) };
}
