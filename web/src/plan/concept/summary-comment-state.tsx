import { atom, useAtomValue, useSetAtom } from "jotai";
import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from "react";

import { featureOfKey } from "@/plan/api/page-key";
import type { SummaryComments, ThreadView } from "@/plan/api/schema-comments";
import type { ConceptPage } from "@/plan/api/schema-concept";
import { getSummaryComments } from "@/plan/comments/api";
import { commentsByFeatureAtom } from "@/plan/comments/state";
import { connectionEpochAtom, serverInfoAtom } from "@/plan/state/atoms";

import { sentenceCitations } from "./column-context";
import { runOfSentence } from "./fragments";
import { pageKeyOfSummary } from "./page-state";
import type { OpenRun } from "./types";

type SummaryRead =
  | {
      data: SummaryComments;
      threads: ReadonlyMap<string, ThreadView>;
    }
  | { error: string };
const newReads = () => atom<ReadonlyMap<string, SummaryRead>>(new Map());
const noReads = newReads();
const ReadsContext = createContext(noReads);

/** Reuse one placement read for all the rendered sentences of a summary. */
export function useSummaryReads() {
  return useAtomValue(useContext(ReadsContext));
}

function SummaryReadLoader({ pageKey, page }: { pageKey: string; page: ConceptPage }) {
  const feature = featureOfKey(pageKey) ?? "";
  const threadsAtom = useMemo(
    () => atom((get) => get(commentsByFeatureAtom).get(feature)?.threads),
    [feature],
  );
  const threads = useAtomValue(threadsAtom);
  const epoch = useAtomValue(connectionEpochAtom);
  const setReads = useSetAtom(useContext(ReadsContext));
  useEffect(() => {
    const controller = new AbortController();
    void getSummaryComments(feature, pageKey, controller.signal).then((result) => {
      if (controller.signal.aborted) return;
      const read = result.ok
        ? {
            data: result.value,
            threads: new Map(result.value.threads.map((thread) => [thread.id, thread])),
          }
        : { error: result.message };
      setReads((reads) => new Map(reads).set(pageKey, read));
    });
    return () => controller.abort();
  }, [epoch, feature, page, pageKey, setReads, threads]);
  return null;
}

function openSummaryKeys(pageKey: string, page: ConceptPage, open: OpenRun[]) {
  const keys = new Map<string, string>();
  for (const block of page.blocks) {
    if (block.kind !== "paragraph") continue;
    for (const sentence of block.sentences) {
      if (!runOfSentence(open, sentence, null)) continue;
      for (const { summary } of sentenceCitations(sentence)) {
        const key = pageKeyOfSummary(page, summary);
        if (key !== pageKey) keys.set(key, summary);
      }
    }
  }
  return keys;
}

export function SummaryCommentScope({
  pageKey,
  page,
  open,
  citedPage,
  children,
}: {
  pageKey: string;
  page: ConceptPage;
  open?: OpenRun[];
  citedPage?: (summary: string) => ConceptPage | null;
  children: ReactNode;
}) {
  const hosted = useAtomValue(serverInfoAtom)?.hosted != null;
  const [reads] = useState(newReads);
  return (
    <ReadsContext.Provider value={hosted ? reads : noReads}>
      {hosted && <SummaryReadLoader pageKey={pageKey} page={page} />}
      {hosted &&
        open &&
        citedPage &&
        [...openSummaryKeys(pageKey, page, open)].map(([key, summary]) => {
          const cited = citedPage(summary);
          return cited && <SummaryReadLoader key={key} pageKey={key} page={cited} />;
        })}
      {children}
    </ReadsContext.Provider>
  );
}
