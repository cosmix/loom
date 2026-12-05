import { useAtomValue } from "jotai/react";
import { useCallback, useEffect, useId, useRef, useState } from "react";
import { Link } from "react-router";

import { Button } from "@/components/ui/button";
import { apiGet, type ApiResult } from "@/plan/api/client";
import { settleSnapshotViewSchema, type SettleSnapshotView } from "@/plan/api/schema-reviews";
import { visibleControls } from "@/plan/chat/visible-controls";
import { featureHref } from "@/plan/feature/use-feature";
import { docRel } from "@/plan/files/address";
import { canEditRole, roleForFeatureAtom } from "@/plan/members/role-atoms";
import { serverInfoAtom } from "@/plan/state/atoms";
import { SettlementReviews } from "@/plan/trace/settle-confirm";

import { fetchHistory, versionKindSchema, type HistoryQuery, type VersionView } from "./api";
import { HistoryLoadState, HistoryPaging, useHistoryPages } from "./paging";
import { HistorySelection, type HistoryActions } from "./selection";
import { authorPeople, VERSION_KIND_LABELS, versionLabel, VersionRow } from "./version-row";

import "./history.css";

export type { HistoryComparison, HistoryRestore } from "./selection";

export interface HistoryPanelProps extends HistoryActions {
  id?: string;
  path: string;
  onClose?: () => void;
}

type RowSelection = {
  selected: VersionView[];
  onSelect: (version: VersionView) => void;
  onClear: () => void;
  rememberPeople: (versions: VersionView[]) => void;
};

const versionCursor = ({ id }: VersionView) => id;

function SelectVersion({
  feature,
  version,
  selected,
  onSelect,
}: Pick<RowSelection, "selected" | "onSelect"> & { feature: string; version: VersionView }) {
  const checked = selected.some(({ id }) => id === version.id);
  return (
    <label className="history-pick">
      <input
        type="checkbox"
        aria-label={`Select ${versionLabel(version)} · ${visibleControls(version.id.slice(0, 7))}`}
        checked={checked}
        disabled={!checked && selected.length === 2}
        onChange={() => onSelect(version)}
      />
      <VersionRow feature={feature} version={version} />
    </label>
  );
}

function VersionSnapshot({ version }: { version: string }) {
  const [snapshot, setSnapshot] = useState<ApiResult<SettleSnapshotView>>();
  useEffect(() => {
    const controller = new AbortController();
    const query = new URLSearchParams({ version });
    void apiGet(`/api/reviews/snapshot?${query}`, settleSnapshotViewSchema, controller.signal).then(
      (result) => {
        if (!controller.signal.aborted) setSnapshot(result);
      },
    );
    return () => controller.abort();
  }, [version]);
  // Older settle versions may have no recorded reviews.
  return (
    <div aria-live="polite">
      {snapshot?.ok && (
        <div className="space-y-1 text-sm text-muted-foreground">
          <p className="font-medium">Reviews at settlement</p>
          <SettlementReviews {...snapshot.value} />
        </div>
      )}
      {snapshot?.ok === false && snapshot.status !== 404 && (
        <p>Could not load reviews at settlement.</p>
      )}
    </div>
  );
}

function SettleSnapshot({ version }: { version: VersionView }) {
  return version.kind === "settle" && version.settled !== false ? (
    <VersionSnapshot key={version.id} version={version.id} />
  ) : null;
}

function Checkpoints({
  path,
  parent,
  selection,
}: {
  path: string;
  parent: VersionView;
  selection: RowSelection;
}) {
  const read = useCallback(
    (before: string | undefined, signal: AbortSignal) =>
      fetchHistory(path, { group: parent.group, before }, signal),
    [path, parent.group],
  );
  const page = useHistoryPages(read, versionCursor);
  const { rememberPeople } = selection;
  useEffect(() => rememberPeople(page.entries), [rememberPeople, page.entries]);
  if (!page.entries.length) return <HistoryLoadState compact {...page} />;

  return (
    <ol className="history-checkpoints">
      {page.entries
        .filter(({ id }) => id !== parent.id)
        .map((version) => (
          <li key={version.id}>
            <SelectVersion feature={page.feature} version={version} {...selection} />
            <SettleSnapshot version={version} />
          </li>
        ))}
    </ol>
  );
}

function TimelineEntry({
  path,
  feature,
  version,
  selection,
}: {
  path: string;
  feature: string;
  version: VersionView;
  selection: RowSelection;
}) {
  const [expanded, setExpanded] = useState(false);
  const id = useId();
  return (
    <li className="history-entry">
      <SelectVersion feature={feature} version={version} {...selection} />
      <SettleSnapshot version={version} />
      {version.checkpoints > 1 && (
        <Button
          type="button"
          className="plan-button history-expand"
          data-look="quiet"
          aria-expanded={expanded}
          aria-controls={id}
          onClick={() => setExpanded(!expanded)}
        >
          {expanded ? "Hide" : "Show"} {version.checkpoints} checkpoints
        </Button>
      )}
      <div id={id} hidden={!expanded}>
        {expanded && <Checkpoints path={path} parent={version} selection={selection} />}
      </div>
    </li>
  );
}

type TimelineListProps = {
  path: string;
  filters: HistoryQuery;
  selection: RowSelection;
  actions: HistoryActions;
};

function TimelineList({ path, filters, selection, actions }: TimelineListProps) {
  const { kind, person } = filters;
  const read = useCallback(
    (before: string | undefined, signal: AbortSignal) =>
      fetchHistory(path, { before, kind, person }, signal),
    [path, kind, person],
  );
  const page = useHistoryPages(read, versionCursor);
  const { rememberPeople } = selection;
  useEffect(() => rememberPeople(page.entries), [rememberPeople, page.entries]);
  if (!page.entries.length && (page.loading || page.error)) {
    return <HistoryLoadState compact {...page} />;
  }

  return (
    <>
      {page.feature && (
        <Link className="history-link" to={featureHref(page.feature, "history")}>
          Feature history
        </Link>
      )}
      <TimelineActions path={path} selection={selection} actions={actions} feature={page.feature} />
      {page.entries.length ? (
        <>
          <ol aria-label="Document versions" className="history-list">
            {page.entries.map((version) => (
              <TimelineEntry
                key={version.id}
                path={path}
                feature={page.feature}
                version={version}
                selection={selection}
              />
            ))}
          </ol>
          <HistoryPaging {...page} />
        </>
      ) : (
        <HistoryLoadState compact {...page} />
      )}
    </>
  );
}

function TimelineActions({
  path,
  selection,
  actions,
  feature,
}: {
  path: string;
  selection: RowSelection;
  actions: HistoryActions;
  feature: string;
}) {
  const roleForFeature = useAtomValue(roleForFeatureAtom);
  return (
    <HistorySelection
      key={JSON.stringify(selection.selected.map(({ id }) => id))}
      path={path}
      selected={selection.selected}
      canRestore={canEditRole(roleForFeature(feature || null))}
      onClear={selection.onClear}
      {...actions}
    />
  );
}

function HistoryFilters({
  filters,
  setFilters,
  people,
}: {
  filters: HistoryQuery;
  setFilters: (next: HistoryQuery) => void;
  people: ReadonlyMap<string, string>;
}) {
  return (
    <div className="history-controls">
      <label>
        Kind
        <select
          value={filters.kind ?? ""}
          onChange={(event) => {
            const kind = versionKindSchema.safeParse(event.target.value);
            setFilters({ ...filters, kind: kind.data });
          }}
        >
          <option value="">All kinds</option>
          {versionKindSchema.options.map((kind) => (
            <option key={kind} value={kind}>
              {VERSION_KIND_LABELS[kind]}
            </option>
          ))}
        </select>
      </label>
      <label>
        Person
        <select
          value={filters.person ?? ""}
          onChange={(event) => setFilters({ ...filters, person: event.target.value || undefined })}
        >
          <option value="">Everyone</option>
          {[...people]
            .sort((a, b) => a[1].localeCompare(b[1]))
            .map(([id, name]) => (
              <option key={id} value={id}>
                {visibleControls(name)}
              </option>
            ))}
        </select>
      </label>
    </div>
  );
}

function rememberContributors(people: ReadonlyMap<string, string>, versions: VersionView[]) {
  const next = new Map(people);
  for (const version of versions) {
    for (const { author } of version.people) {
      for (const { id, name } of authorPeople(author)) next.set(id, name);
    }
  }
  return next.size === people.size && [...next].every(([id, name]) => people.get(id) === name)
    ? people
    : next;
}

function DocumentHistory({ path, id, onClose, ...actions }: HistoryPanelProps) {
  const heading = useId();
  const closeButton = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    closeButton.current?.focus();
  }, []);
  const [filters, setFilters] = useState<HistoryQuery>({});
  const [selected, setSelected] = useState<VersionView[]>([]);
  const [people, setPeople] = useState<ReadonlyMap<string, string>>(new Map());
  const rememberPeople = useCallback((versions: VersionView[]) => {
    if (versions.length) setPeople((known) => rememberContributors(known, versions));
  }, []);

  function onSelect(version: VersionView) {
    setSelected((previous) => {
      if (previous.some(({ id }) => id === version.id))
        return previous.filter(({ id }) => id !== version.id);
      if (previous.length === 2) return previous;
      return [...previous, version].sort(
        (a, b) => b.made_at - a.made_at || b.id.localeCompare(a.id),
      );
    });
  }

  return (
    <aside
      id={id}
      className="history-panel"
      aria-labelledby={heading}
      onKeyDown={(event) => {
        if (onClose && !event.defaultPrevented && event.key === "Escape") {
          event.stopPropagation();
          onClose();
        }
      }}
    >
      <div className="history-heading">
        <h2 id={heading}>Document history</h2>
        {onClose && (
          <Button
            ref={closeButton}
            type="button"
            className="plan-button"
            data-look="quiet"
            onClick={onClose}
          >
            Close history
          </Button>
        )}
      </div>
      <HistoryFilters filters={filters} setFilters={setFilters} people={people} />
      <TimelineList
        key={JSON.stringify(filters)}
        path={path}
        filters={filters}
        selection={{ selected, onSelect, rememberPeople, onClear: () => setSelected([]) }}
        actions={actions}
      />
    </aside>
  );
}

export function HistoryPanel({ path, ...props }: HistoryPanelProps) {
  const hosted = useAtomValue(serverInfoAtom)?.hosted;
  if (!hosted) return null;
  const relative = docRel(path);
  return <DocumentHistory key={relative} path={relative} {...props} />;
}
