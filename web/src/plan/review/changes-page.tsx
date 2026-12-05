import { useAtomValue } from "jotai";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { Link, useLocation } from "react-router";

import { useDiffViewCollapse } from "@/plan/chat/sheet-state";
import { DiffView } from "@/plan/diff/diff-view";
import { serverInfoAtom } from "@/plan/state/atoms";
import { ActionError } from "@/plan/ui/action-error";
import { LoadState } from "@/plan/ui/load-state";

import "./changed-since.css";
import {
  ComparisonBody,
  ComparisonList,
  MarkAllButton,
  changesFrom,
  useChangedSince,
  withSelected,
} from "./changed-since";
import {
  hostedSeenScopeAtom,
  useHostedDiff,
  useHostedMarkAll,
  useHostedSeenList,
  type HostedChange,
  type SeenScope,
} from "./changed-since-hosted";
import { PathText, type Row } from "./changed-since-parts";
import { checkpointAtom } from "./checkpoint";
import { hashesAtom } from "./live";

/**
 * Nothing left to review, and the way back to where the reader came from (else Home). When Mark
 * all seen empties the list, its button goes with it; the way back takes the focus it held, so
 * the focus does not drop to the page body.
 */
function NothingChanged({ from }: { from: string | null }) {
  const back = useRef<HTMLAnchorElement>(null);
  useEffect(() => {
    const active = document.activeElement;
    if (!active || active === document.body || !active.isConnected) back.current?.focus();
  }, []);
  return (
    <LoadState state="empty" title="Nothing changed since you looked.">
      <Link ref={back} to={from ?? "/"} className="changed-since__link">
        {from ? "Back to where you were" : "Go to Home"}
      </Link>
    </LoadState>
  );
}

/** The comparison once the checkpoint and the live hashes are known, keyed by project. */
function SoloChangesBody({ from }: { from: string | null }) {
  const changes = useChangedSince();
  const projectKey = useAtomValue(serverInfoAtom)?.project_key;
  const checkpoint = useAtomValue(checkpointAtom);
  const hashes = useAtomValue(hashesAtom);
  if (!projectKey || !checkpoint || !hashes) {
    return <LoadState state="loading" title="Loading changes" />;
  }
  return (
    <ComparisonList key={projectKey} changes={changes} empty={<NothingChanged from={from} />} />
  );
}

function HostedDiff({
  change,
  diff,
  underRow,
}: {
  change: HostedChange;
  diff: ReturnType<typeof useHostedDiff>;
  underRow: boolean;
}) {
  const { result, retry, mark } = diff;
  return (
    <section className="changed-since__diff" aria-label="Selected document's changes">
      {!underRow && <PathText path={change.path} />}
      {!result ? (
        <LoadState state="loading" title="Loading the diff" />
      ) : result.ok ? (
        <DiffView
          path={change.path}
          before={change.from === null ? null : result.value.before}
          after={change.to === null ? null : result.value.after}
          feature={result.value.feature}
          passages={change.change === "changed" ? result.value.passages : undefined}
          contributors={result.value.contributors}
        />
      ) : (
        <LoadState
          state="error"
          message={result.message}
          action={{ label: "Retry diff", onClick: retry }}
        />
      )}
      {mark.error && (
        <LoadState
          state="error"
          size="compact"
          title="Could not mark this document seen"
          message={mark.error}
          action={{ label: "Retry marking seen", onClick: mark.retry }}
        />
      )}
    </section>
  );
}

function HostedComparison({
  load,
  rows,
  selection,
  diff,
  empty,
  onOpen,
  retry,
}: {
  load: ReturnType<typeof useHostedSeenList>["load"];
  rows: Row[];
  selection: HostedChange | null;
  diff: ReturnType<typeof useHostedDiff>;
  empty: ReactNode;
  onOpen: (row: Row) => void;
  retry: () => void;
}) {
  const error = load?.error && (
    <LoadState
      state="error"
      size="compact"
      title="Could not load changes"
      message={load.error}
      action={{ label: "Retry changes", onClick: retry }}
    />
  );
  if (!load) return <LoadState state="loading" title="Loading changes" />;
  if (!rows.length) return error || empty;
  return (
    <ComparisonBody
      rows={rows}
      selected={selection?.path ?? null}
      renderDiff={(underRow) =>
        selection && <HostedDiff change={selection} diff={diff} underRow={underRow} />
      }
      sourceOf={() => "seen"}
      status={error}
      onOpen={onOpen}
    />
  );
}

function HostedMarkControls({
  mark,
  hasChanges,
  onClick,
}: {
  mark: ReturnType<typeof useHostedMarkAll>;
  hasChanges: boolean;
  onClick: () => void;
}) {
  if (!hasChanges && !mark.pending && !mark.error) return null;
  return (
    <>
      <MarkAllButton pending={mark.pending} onClick={onClick} />
      {mark.error && <ActionError title="Could not mark all seen" message={mark.error} />}
    </>
  );
}

function HostedChangesBody({ scope, from }: { scope: SeenScope | null; from: string | null }) {
  const { load, retry } = useHostedSeenList();
  const [selection, setSelection] = useState<HostedChange | null>(null);
  const mark = useHostedMarkAll(scope);
  const diff = useHostedDiff(scope, selection);
  const changes = load?.changes ?? [];
  const empty = <NothingChanged from={from} />;
  const rows = withSelected(
    changes,
    selection?.path ?? null,
    diff.mark.saved ? "seen" : selection?.change,
  );
  const onOpen = (row: Row) => {
    if (mark.pending) return;
    const change = changes.find(({ path }) => path === row.path);
    if (!change) return;
    if (
      change.path === selection?.path &&
      change.to === selection.to &&
      change.from === selection.from
    ) {
      return;
    }
    setSelection(change);
  };
  const markAll = () => {
    if (mark.pending) return;
    setSelection(null);
    void mark.markAll();
  };

  return (
    <ComparisonList
      changes={changes}
      empty={empty}
      personal={{
        body: scope ? (
          <HostedComparison {...{ load, rows, selection, diff, empty, onOpen, retry }} />
        ) : (
          <LoadState state="empty" title="Open a feature to see what changed." />
        ),
        controls: (
          <HostedMarkControls mark={mark} hasChanges={changes.length > 0} onClick={markAll} />
        ),
        clearSelection: () => setSelection(null),
      }}
    />
  );
}

/**
 * "Changed since you looked": the documents edited since the reader last viewed them, across the
 * page's width so a side-by-side diff has room. Arriving (from the activity popover or a link)
 * puts focus on the heading, so a screen reader starts at the page's title. The chat side panel
 * collapses on arrival for the same room.
 */
export function ChangesPage() {
  useDiffViewCollapse();
  const location = useLocation();
  const info = useAtomValue(serverInfoAtom);
  const hosted = info?.hosted != null;
  const scope = useAtomValue(hostedSeenScopeAtom);
  const from = changesFrom(location.state);
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    heading.current?.focus({ preventScroll: true });
  }, [location.key]);
  return (
    <div className="changes-page">
      <header className="changes-page__head">
        <p className="plan-eyebrow">Review</p>
        <h1 ref={heading} tabIndex={-1} className="plan-page-title">
          {hosted ? "What changed since you last looked" : "Changed since you looked"}
        </h1>
        <p className="changes-page__lede">
          {hosted
            ? "Documents that changed since you last viewed them."
            : "Documents that changed since you last looked at them in this browser."}
        </p>
        <p className="plan-fine">
          Opening a document’s changes marks it seen. Mark all seen starts over from now.
        </p>
      </header>
      {hosted ? (
        <HostedChangesBody key={scope?.key} scope={scope} from={from} />
      ) : (
        <SoloChangesBody from={from} />
      )}
    </div>
  );
}
