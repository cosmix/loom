import { useAtomValue, useStore } from "jotai/react";
import { useEffect, useRef, useState, type JSX, type RefObject } from "react";

import { ErrorPanel } from "@/aurora-ui/feedback/HazardPanel";
import { docRel } from "@/plan/files/address";
import { followLiveDoc } from "@/plan/live/follow-live-doc";
import { openLiveDoc, type LiveDocHandle } from "@/plan/live/provider";
import { planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import type { Store } from "@/state/store";

import type {
  EditorHandle,
  EditorMode,
  SourceEditorHandle,
  SourceEditorOptions,
} from "./codemirror";
import { loadCodeMirror } from "./load";

export interface SourceEditorProps {
  path: string;
  text: string;
  readOnly?: boolean;
  onChange?(text: string): void;
  onSave?(): void;
  onLiveEditable?(editable: boolean): void;
  /** The mode the toolbar shows. The editor is built in it and follows it without a rebuild. */
  mode: EditorMode;
  /** Mod-click on a link in live preview; the raw href from the Markdown source. */
  onFollowLink?(href: string): void;
  /** 1-based lines marked in the gutter. */
  gutterMarks?: number[];
  /** Receives the editor for scroll and selection lookups once it has been built. */
  handleRef?: RefObject<EditorHandle | null>;
}

type Phase = "loading" | "ready" | "failed";

function sourceOptions(
  latest: RefObject<SourceEditorProps>,
  live?: LiveDocHandle,
): SourceEditorOptions {
  return {
    doc: live ? "" : latest.current.text,
    live,
    readOnly: latest.current.readOnly,
    onChange: live ? undefined : (next) => latest.current.onChange?.(next),
    onSave: live ? undefined : () => latest.current.onSave?.(),
    mode: latest.current.mode,
    onFollowLink: (href) => latest.current.onFollowLink?.(href),
  };
}

function bindLiveSource(
  store: Store,
  path: string,
  callbacks: {
    loading: ReturnType<typeof loadCodeMirror>;
    ready(module: Awaited<ReturnType<typeof loadCodeMirror>>, live: LiveDocHandle): void;
    wait(): void;
    fail(): void;
    permissions(live: LiveDocHandle): void;
  },
): () => void {
  let bound: LiveDocHandle | undefined;
  const release = followLiveDoc(openLiveDoc(store, path), (live, isCurrent) => {
    bound = undefined;
    callbacks.wait();
    void Promise.all([callbacks.loading, live.synced])
      .then(([module]) => {
        if (!isCurrent()) return;
        callbacks.ready(module, live);
        bound = live;
      })
      .catch(() => {
        if (isCurrent()) callbacks.fail();
      });
  });
  // A reconnect can change editability while retaining the same handle and undo history.
  const unsubscribe = store.get(planSocketAtom)?.subscribe("live", (message) => {
    if (bound && message.event === "opened" && message.path === path) callbacks.permissions(bound);
  });
  return () => {
    unsubscribe?.();
    if (bound?.awareness.getLocalState()?.cursor != null) {
      bound.awareness.setLocalStateField("cursor", null);
    }
    release();
  };
}

function useSourceEditorHost(props: SourceEditorProps) {
  const { path, readOnly = false } = props;
  const store = useStore();
  const hosted = useAtomValue(serverInfoAtom)?.hosted != null;
  const soloReadOnly = !hosted && readOnly;
  const host = useRef<HTMLDivElement>(null);
  const handle = useRef<SourceEditorHandle | null>(null);
  const latest = useRef(props);
  latest.current = props;
  const [phase, setPhase] = useState<Phase>("loading");
  useEffect(() => {
    let cancelled = false;
    setPhase("loading");
    const loading = loadCodeMirror();
    const ready = (module: Awaited<typeof loading>, live?: LiveDocHandle) => {
      const parent = host.current;
      if (cancelled || !parent) return;
      if (live && handle.current) handle.current.rebindLive(live);
      else handle.current = module.createSourceEditor(parent, sourceOptions(latest, live));
      if (latest.current.handleRef) latest.current.handleRef.current = handle.current;
      if (live) latest.current.onLiveEditable?.(live.editable);
      setPhase("ready");
    };
    const fail = () => !cancelled && setPhase("failed");
    const wait = () => {
      handle.current?.rebindLive(null);
      latest.current.onLiveEditable?.(false);
      setPhase("loading");
    };
    const permissions = (live: LiveDocHandle) => {
      handle.current?.setReadOnly(latest.current.readOnly ?? false);
      latest.current.onLiveEditable?.(live.editable);
    };
    const release = hosted
      ? bindLiveSource(store, docRel(path), { loading, ready, wait, fail, permissions })
      : undefined;
    if (!hosted) void loading.then((module) => ready(module)).catch(fail);
    return () => {
      cancelled = true;
      const editor = handle.current;
      editor?.destroy();
      release?.();
      handle.current = null;
      if (latest.current.handleRef?.current === editor) latest.current.handleRef.current = null;
    };
  }, [path, hosted, soloReadOnly, store]);
  useSourceEditorUpdates(props, handle, phase, hosted);
  return { host, phase };
}

function useSourceEditorUpdates(
  { text, readOnly = false, gutterMarks, mode }: SourceEditorProps,
  handle: RefObject<SourceEditorHandle | null>,
  phase: Phase,
  hosted: boolean,
): void {
  useEffect(() => {
    const editor = handle.current;
    if (!hosted && phase === "ready" && editor && editor.getText() !== text) editor.setText(text);
  }, [handle, hosted, phase, text]);
  useEffect(() => {
    if (hosted) handle.current?.setReadOnly(readOnly);
  }, [handle, hosted, phase, readOnly]);
  useEffect(() => {
    const editor = handle.current;
    if (phase === "ready" && editor && editor.mode() !== mode) editor.setMode(mode);
  }, [handle, phase, mode]);
  useEffect(() => {
    if (phase === "ready") handle.current?.setGutterMarks?.(gutterMarks ?? []);
  }, [handle, phase, gutterMarks]);
}

/**
 * The CodeMirror source surface for one document. Solo editors follow the text prop
 * and rebuild on read-only changes. Hosted editors follow their live document and rebind
 * in place when the provider replaces it.
 */
export function SourceEditor(props: SourceEditorProps): JSX.Element {
  const { host, phase } = useSourceEditorHost(props);
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      {phase === "loading" ? (
        <p role="status" className="px-3 py-2 text-[13px] text-muted-foreground">
          Loading editor
        </p>
      ) : null}
      {phase === "failed" ? (
        <div role="alert" className="p-3">
          <ErrorPanel title="The editor failed to load" message="Reload the page to try again." />
        </div>
      ) : null}
      <div ref={host} className="min-h-0 flex-1 overflow-auto" />
    </div>
  );
}
