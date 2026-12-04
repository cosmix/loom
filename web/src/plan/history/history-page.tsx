import { useAtomValue } from "jotai/react";
import { useCallback } from "react";
import { Link, useParams, useSearchParams } from "react-router";

import { Untrusted } from "@/plan/chat/visible-controls";
import { serverInfoAtom } from "@/plan/state/atoms";

import { fetchFeatureHistory, type FeatureHistoryEntry } from "./api";
import { HistoryLoadState, HistoryPaging, useHistoryPages } from "./paging";
import type { HistoryActions } from "./selection";
import { HistoryPanel } from "./timeline";
import { VersionRow } from "./version-row";

export type HistoryPageProps = HistoryActions;

const featureCursor = ({ version }: FeatureHistoryEntry) => version.id;

function FeatureHistory({ feature }: { feature: string }) {
  const read = useCallback(
    (before: string | undefined, signal: AbortSignal) =>
      fetchFeatureHistory(feature, before, signal),
    [feature],
  );
  const page = useHistoryPages(read, featureCursor);
  if (!page.entries.length) return <HistoryLoadState {...page} />;

  return (
    <>
      <ol aria-label="Feature versions" className="history-list">
        {page.entries.map(({ path, gone, version }) => (
          <li key={JSON.stringify([path, version.id])} className="history-entry">
            <div className="history-path">
              <Link className="history-link" to={`?${new URLSearchParams({ path })}`}>
                <Untrusted text={path} />
              </Link>
              {gone && <span className="history-removed">Removed</span>}
            </div>
            <VersionRow feature={feature} version={version} />
          </li>
        ))}
      </ol>
      <HistoryPaging {...page} />
    </>
  );
}

export function HistoryPage(props: HistoryPageProps) {
  const hosted = useAtomValue(serverInfoAtom)?.hosted;
  const { feature } = useParams();
  const [query] = useSearchParams();
  if (!hosted || !feature) return null;
  const path = query.get("path");

  return (
    <section className="history-page">
      <h1>Feature history</h1>
      {path ? (
        <>
          <div className="history-path">
            <Untrusted text={path} />
          </div>
          <HistoryPanel path={path} {...props} />
        </>
      ) : (
        <FeatureHistory key={feature} feature={feature} />
      )}
    </section>
  );
}
