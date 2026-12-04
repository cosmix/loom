import { useAtomValue } from "jotai/react";
import { useLayoutEffect } from "react";

import { isOverviewKey } from "@/plan/api/page-key";
import type { ConceptPage } from "@/plan/api/schema-concept";
import { useCitedPages } from "@/plan/concept/cited-pages";
import { canOpen } from "@/plan/concept/column-context";
import { findSite, runFor } from "@/plan/concept/column-model";
import { columnPage } from "@/plan/concept/fragments";
import { conceptPageAtom } from "@/plan/concept/page-state";
import type { OpenRun } from "@/plan/concept/types";
import { openRunsAtom } from "@/plan/concept/view-state";
import type { Store } from "@/state/store";

import type { FollowView } from "./follow-wire";
import { followTargetAtom } from "./presence-atoms";

type Props = {
  pageKey: string;
  store: Store;
  target: string;
  open: NonNullable<FollowView["open"]>;
};

function SyncOpenRuns({ store, pageKey, target, open, page }: Props & { page: ConceptPage }) {
  const cited = useCitedPages(pageKey, page);
  useLayoutEffect(() => {
    if (store.get(followTargetAtom) !== target) return;
    const column = columnPage(page);
    const parents = new Set(open.filter(([, parent]) => parent === null).map(([id]) => id));
    const next: OpenRun[] = [];
    for (const [id, parent] of open) {
      if (parent !== null && !parents.has(parent)) continue;
      const site = findSite(column, cited.lookup, pageKey, id, parent);
      if (
        site &&
        canOpen(site.sentence) &&
        !next.some((run) => run.sentenceId === id && run.parent === parent)
      ) {
        next.push(runFor(site, isOverviewKey(pageKey)));
      }
    }
    const atom = openRunsAtom(pageKey);
    const current = store.get(atom);
    if (
      current.length !== next.length ||
      current.some(
        (run, i) => run.sentenceId !== next[i]?.sentenceId || run.parent !== next[i]?.parent,
      )
    ) {
      store.set(atom, next);
    }
  }, [store, pageKey, target, open, page, cited.lookup]);
  return null;
}

export function FollowConcept(props: Props) {
  const { page } = useAtomValue(conceptPageAtom(props.pageKey));
  return page ? <SyncOpenRuns {...props} page={page} /> : null;
}
