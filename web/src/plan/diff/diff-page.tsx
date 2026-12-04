import { useAtomValue, useSetAtom } from "jotai/react";
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type JSX } from "react";
import { Link, useNavigate, useSearchParams } from "react-router";

import { Button } from "@/components/ui/button";
import type { ApiResult } from "@/plan/api/client";
import type { DiffTexts } from "@/plan/api/schema-files";
import { useDiffViewCollapse } from "@/plan/chat/sheet-state";
import { Untrusted } from "@/plan/chat/visible-controls";
import { toAddress } from "@/plan/files/address";
import { fetchHeadDiff, fetchTurnDiff } from "@/plan/files/api";
import { openDocAtom, previousOpenTextAtom } from "@/plan/files/atoms";
import { fetchComparison, type ComparisonView, type Passage } from "@/plan/history/api";
import { passageText } from "@/plan/history/passage-blocks";
import { RestoreDialog, type RestoreTarget } from "@/plan/history/restore-dialog";
import { canEditRole, roleFeatureAtom, roleForFeatureAtom } from "@/plan/members/role-atoms";
import { serverInfoAtom } from "@/plan/state/atoms";
import { fetchSettledComparison } from "@/plan/trace/settled-changes";
import { LoadState } from "@/plan/ui/load-state";

import { DiffView } from "./diff-view";
import { openDiff, openHistoryDiff } from "./open-diff";

export interface DiffPageProps {
  path: string;
  kind: "turn" | "open" | "head";
  /** The full turn id; only read for `kind: "turn"`. */
  turn?: string | null;
}

const KIND_LABEL = {
  turn: "Changes in a turn",
  open: "Changes while open",
  head: "Uncommitted changes",
};

type Load =
  | { status: "loading" }
  | { status: "ready"; diff: DiffTexts }
  | { status: "failed"; code: number; message: string };

/** Fetches a turn or head diff; `attempt` re-runs it for Retry. */
function useServerDiff(kind: "turn" | "head", path: string, turn: string | null | undefined) {
  const [load, setLoad] = useState<Load>({ status: "loading" });
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    let cancelled = false;
    setLoad({ status: "loading" });
    const request: Promise<ApiResult<DiffTexts>> =
      kind === "turn" ? fetchTurnDiff(turn ?? "", path) : fetchHeadDiff(path);
    void request.then((result) => {
      if (cancelled) return;
      setLoad(
        result.ok
          ? { status: "ready", diff: result.value }
          : { status: "failed", code: result.status, message: result.message },
      );
    });
    return () => {
      cancelled = true;
    };
  }, [kind, path, turn, attempt]);
  return { load, retry: useCallback(() => setAttempt((n) => n + 1), []) };
}

function Header({ label, path }: { label: string; path: string }): JSX.Element {
  return (
    <header className="flex flex-wrap items-baseline gap-x-3 border-b border-hairline px-4 py-2 text-[13px]">
      <span className="font-medium">{label}</span>
      <span className="font-mono text-muted-foreground">
        <Untrusted text={path} />
      </span>
      <Link to={toAddress(path)} className="underline">
        Back to the document
      </Link>
    </header>
  );
}

function NotFound({ kind, path }: { kind: "turn" | "head"; path: string }): JSX.Element {
  if (kind === "head") {
    return <LoadState state="not_found" title="This document no longer exists" />;
  }
  return (
    <LoadState
      state="not_found"
      title="This turn's diff is gone"
      message="This turn's diff is gone: loom plan restarted. The uncommitted diff still shows the work."
    >
      <Link to={openDiff("head", path)} className="underline">
        Show the uncommitted diff
      </Link>
    </LoadState>
  );
}

// Turn and head diffs attach to the chat with anchor null: the page has no sections to give
// either text (only the open-document diff passes them).
function ServerDiff({ kind, path, turn }: DiffPageProps & { kind: "turn" | "head" }): JSX.Element {
  const { load, retry } = useServerDiff(kind, path, turn);
  if (load.status === "loading") return <LoadState state="loading" title="Loading the diff" />;
  if (load.status === "failed") {
    if (load.code === 404) return <NotFound kind={kind} path={path} />;
    return (
      <LoadState
        state="error"
        title="The diff did not load"
        message={load.message}
        action={{ label: "Retry", onClick: retry }}
      />
    );
  }
  return <DiffView before={load.diff.before} after={load.diff.after} path={path} />;
}

function OpenDiff({ path }: { path: string }): JSX.Element {
  const previous = useAtomValue(previousOpenTextAtom);
  const open = useAtomValue(openDocAtom);
  const after = open && open.doc.path === path ? open.doc.text : null;
  if (!open || !previous || previous.path !== path || after === null) {
    return <LoadState state="empty" title="Nothing changed while open" />;
  }
  return <DiffView before={previous.text} after={after} path={path} sections={open.doc.sections} />;
}

function DiffBody({ path, kind, turn }: DiffPageProps): JSX.Element {
  if (kind === "open") return <OpenDiff path={path} />;
  // No turn id: the server would answer 400 and Retry could not change that, so do not ask.
  if (kind === "turn" && !turn) return <NotFound kind="turn" path={path} />;
  return <ServerDiff kind={kind} path={path} turn={turn} />;
}

function useComparison(path: string, from: string, to: string) {
  const [result, setResult] = useState<ApiResult<ComparisonView>>();
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    const controller = new AbortController();
    const request =
      from === "settled" && to === "current"
        ? fetchSettledComparison(path, controller.signal)
        : fetchComparison(path, { from, to }, controller.signal);
    void request.then((answer) => {
      if (!controller.signal.aborted) setResult(answer);
    });
    return () => controller.abort();
  }, [path, from, to, attempt]);
  function retry() {
    setResult(undefined);
    setAttempt((n) => n + 1);
  }
  return { result, retry };
}

type VersionSides = {
  path: string;
  from: string;
  to: string;
  opened: boolean;
};

function VersionDiff({ path, from, to, opened, turn }: VersionSides & { turn?: string | null }) {
  const { result, retry } = useComparison(path, from, to);
  if (!result) return <LoadState state="loading" title="Loading the comparison" />;
  if (turn && !result.ok && result.status === 404 && result.message === "No such version.") {
    return <ServerDiff kind="turn" path={path} turn={turn} />;
  }
  if (!result.ok)
    return (
      <LoadState
        state={result.status === 404 ? "not_found" : "error"}
        title="The comparison did not load"
        message={result.message}
        action={{ label: "Retry", onClick: retry }}
      />
    );
  return (
    <ComparedDocument
      path={path}
      from={from}
      to={to}
      opened={opened}
      comparison={result.value}
      retry={retry}
    />
  );
}

function useComparisonRole(feature: string) {
  const roleForFeature = useAtomValue(roleForFeatureAtom);
  const setRoleFeature = useSetAtom(roleFeatureAtom);
  useLayoutEffect(() => {
    setRoleFeature(feature || null);
    return () => setRoleFeature(null);
  }, [feature, setRoleFeature]);
  return canEditRole(roleForFeature(feature || null));
}

type ComparedDocumentProps = VersionSides & {
  comparison: ComparisonView;
  retry: () => void;
};

function useComparisonRestore({
  path,
  from,
  to,
  opened,
  comparison,
  retry,
}: ComparedDocumentProps) {
  const navigate = useNavigate();
  const opener = useRef<HTMLElement | null>(null);
  const [target, setTarget] = useState<RestoreTarget>();
  const close = () => setTarget(undefined);
  const version = comparison.from;

  function revert({ before, after }: Passage, trigger: HTMLElement | null) {
    if (!version) return;
    const expected = passageText(comparison.after, after);
    if (expected === undefined) return;
    opener.current = trigger;
    setTarget({ path, version, block: { to: comparison.to, before, after, expected } });
  }
  function restore(trigger: HTMLElement) {
    opener.current = trigger;
    if (version) setTarget({ path, version });
  }
  function compareAgain() {
    close();
    if (from === version && to === "current") retry();
    else if (version)
      void navigate(openHistoryDiff(path, version, "current", opened ? "open" : "head"), {
        replace: true,
      });
  }
  return { target, opener, close, revert, restore, compareAgain };
}

function ComparedDocument(props: ComparedDocumentProps) {
  const { path, opened, comparison, retry } = props;
  const editable = useComparisonRole(comparison.feature);
  const canRestore = editable && !!comparison.from;
  const open = useAtomValue(openDocAtom);
  const { target, opener, close, revert, restore, compareAgain } = useComparisonRestore(props);
  return (
    <>
      <DiffView
        path={path}
        {...comparison}
        allowSourceAttachment={editable}
        sections={opened && open?.doc.path === path ? open.doc.sections : undefined}
        onRevert={canRestore ? revert : undefined}
        actions={
          canRestore && (
            <Button
              type="button"
              className="plan-button"
              data-look="quiet"
              onClick={(event) => restore(event.currentTarget)}
            >
              Restore version
            </Button>
          )
        }
      />
      {target && (
        <RestoreDialog
          target={target}
          opener={opener.current}
          onClose={close}
          onRestored={() => {
            close();
            retry();
          }}
          onCompareAgain={compareAgain}
        />
      )}
    </>
  );
}

/** The diff address of file mode: the header and the diff of one kind, with the chat collapsed. */
export function DiffPage(props: DiffPageProps): JSX.Element {
  useDiffViewCollapse();
  const hosted = useAtomValue(serverInfoAtom)?.hosted != null;
  const [query] = useSearchParams();
  const { path, kind, turn } = props;
  const from = hosted ? (kind === "turn" && turn ? `turn:${turn}` : query.get("from")) : null;
  const to = query.get("to") ?? "current";
  const label =
    from === "settled"
      ? "Changes since settled"
      : from && kind === "head"
        ? "Compare versions"
        : KIND_LABEL[kind];
  return (
    <div className="flex min-h-full flex-1 flex-col">
      <Header label={label} path={path} />
      {from ? (
        <VersionDiff
          key={JSON.stringify([path, from, to])}
          path={path}
          from={from}
          to={to}
          opened={kind === "open"}
          turn={kind === "turn" ? turn : undefined}
        />
      ) : hosted && kind === "turn" ? (
        <LoadState state="not_found" title="No turn was selected" />
      ) : (
        <DiffBody {...props} />
      )}
    </div>
  );
}
