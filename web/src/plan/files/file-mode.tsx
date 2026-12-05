import { useAtomValue, useStore } from "jotai/react";
import { useRef, type JSX } from "react";
import { useLocation } from "react-router";

import { useMediaQuery } from "@/lib/use-media-query";
import { ISOLATED_LTR, Untrusted } from "@/plan/chat/visible-controls";
import { CommentMargin } from "@/plan/comments/comment-margin";
import { useFileSocket } from "@/plan/files/api";
import { DiffPage } from "@/plan/diff";
import { parseAddress, type FileAddress } from "@/plan/files/address";
import { openDocAtom, treeAtom } from "@/plan/files/atoms";
import { featureCrumb } from "@/plan/files/heading-parts";
import { ReadingColumn } from "@/plan/files/reading-column";
import { Tree } from "@/plan/files/tree";
import { DrawerOpener, TreeDrawer, TreeDrawerRoot, useTreeDrawer } from "@/plan/files/tree-drawer";
import { SentenceText } from "@/plan/concept/sentence-text";
import { OfferButton } from "@/plan/offers/offer-button";
import { hideExecutionOffers } from "@/plan/feature/checklist-offers";
import { featuresAtom, serverInfoAtom } from "@/plan/state/atoms";
import { DocHeading } from "@/plan/ui/doc-heading";
import { LoadState } from "@/plan/ui/load-state";

/** Wide enough for the 18rem tree beside a reading column. */
const WIDE = "(min-width: 900px)";

/** A missing document: the checklist item that asks for it, with its offer. */
function GapView({
  title,
  feature,
  target,
}: {
  title: string;
  feature: string | null;
  target: string | null;
}): JSX.Element {
  const features = useAtomValue(featuresAtom);
  const hosted = useAtomValue(serverInfoAtom)?.hosted != null;
  const crumbs = feature !== null ? [featureCrumb(feature)] : [];
  const listed = features.find((candidate) => candidate.feature === feature);
  // A hosted planner draws no run or pressure-test offer (use-feature.ts does the same).
  const checklist = hosted && listed ? hideExecutionOffers(listed) : listed;
  const item = checklist?.items.find((candidate) => target !== null && candidate.path === target);
  const stepName = checklist?.steps.find((step) => step.number === item?.step)?.name;
  return (
    <div className="flex flex-col gap-3">
      <DocHeading breadcrumb={[...crumbs, { label: title }]} kind={null} title={title} />
      <p className="px-6 text-[13px] text-muted-foreground">This document is missing.</p>
      {item ? (
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1 px-6 pb-6 text-[13px]">
          <span className="text-muted-foreground">Step {item.step}</span>
          {stepName !== undefined && (
            <span className="text-muted-foreground">
              <Untrusted text={stepName} />
            </span>
          )}
          <span className="font-medium" style={ISOLATED_LTR}>
            <SentenceText text={item.text} />
          </span>
          {item.offer && <OfferButton offer={item.offer} />}
        </div>
      ) : (
        <p className="px-6 pb-6 text-[13px] text-muted-foreground">
          No checklist item asks for it yet.
        </p>
      )}
    </div>
  );
}

/** No document open: the drawer control on narrow screens, then the gap view or a hint. */
function NoDocument({ search, opener }: { search: URLSearchParams; opener?: JSX.Element }) {
  const gap = search.get("gap");
  // A column at least the region's height, so the hint centres in the reading region.
  return (
    <div className="flex min-h-full flex-col">
      {opener}
      {gap ? (
        <GapView title={gap} feature={search.get("feature")} target={search.get("target")} />
      ) : (
        <LoadState state="empty" title="Choose a document from the tree." />
      )}
    </div>
  );
}

/** What the reading region holds: a diff, a document, or the no-document state. */
function FileDocument({
  address,
  search,
  opener,
}: {
  address: FileAddress;
  search: URLSearchParams;
  opener?: JSX.Element;
}) {
  const tree = useAtomValue(treeAtom);
  const doc = useAtomValue(openDocAtom)?.doc;
  const hosted = useAtomValue(serverInfoAtom)?.hosted != null;
  const editor = useRef<HTMLDivElement>(null);
  const editing =
    hosted &&
    search.get("edit") === "1" &&
    doc?.path === address.path &&
    doc.editable &&
    !doc.truncated;
  return (
    <div className={editing ? "grid grid-cols-[minmax(0,1fr)_auto] items-start" : "contents"}>
      <div ref={editor} className={editing ? "col-start-1 row-start-2 min-w-0" : "contents"}>
        <ReadingColumn path={address.path} anchor={address.anchor} tree={tree} opener={opener} />
      </div>
      {editing && <CommentMargin doc={doc} editor={editor} />}
    </div>
  );
}

function DocumentPane({
  address,
  hasPath,
  search,
  opener,
}: {
  address: FileAddress;
  hasPath: boolean;
  search: URLSearchParams;
  opener?: JSX.Element;
}): JSX.Element {
  if (!hasPath) return <NoDocument search={search} opener={opener} />;
  if (address.diff) return <DiffPage path={address.path} kind={address.diff} turn={address.turn} />;
  return <FileDocument address={address} search={search} opener={opener} />;
}

/** The Files tab: the tree beside the reading column, a drawer on narrow screens. */
export function FileMode(): JSX.Element {
  const store = useStore();
  useFileSocket(store);
  const tree = useAtomValue(treeAtom);
  const location = useLocation();
  const wide = useMediaQuery(WIDE);
  const drawer = useTreeDrawer();
  const address = parseAddress(location);
  const hasPath = location.pathname.startsWith("/files/") && location.pathname.length > 7;
  const search = new URLSearchParams(location.search);
  const opener = wide ? undefined : <DrawerOpener />;

  const tab = tree ? (
    <Tree tree={tree} open={hasPath ? address.path : null} />
  ) : (
    <LoadState state="loading" size="compact" title="Loading the documents" />
  );

  return (
    <TreeDrawerRoot drawer={drawer}>
      <div className="flex h-full min-h-0">
        {wide ? (
          <aside className="flex w-72 shrink-0 flex-col border-r border-hairline">{tab}</aside>
        ) : (
          <TreeDrawer drawer={drawer}>{tab}</TreeDrawer>
        )}
        <div
          ref={drawer.reading}
          data-reading-scroll
          role="region"
          aria-label="Document"
          tabIndex={-1}
          className="min-w-0 flex-1 overflow-y-auto outline-none"
        >
          <DocumentPane address={address} hasPath={hasPath} search={search} opener={opener} />
        </div>
      </div>
    </TreeDrawerRoot>
  );
}
