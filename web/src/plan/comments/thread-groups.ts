import type { AnchorView, ThreadView } from "@/plan/api/schema-comments";
import { repoRel } from "@/plan/files/address";

/** The threads about one passage, or about a whole document when `quote` is null. */
export type PassageGroup = {
  key: string;
  quote: string | null;
  threads: ThreadView[];
};

/** One document's passage groups, in the order the passages stand in the document. */
export type DocumentGroup = {
  path: string;
  removed: boolean;
  passages: PassageGroup[];
};

/** The passages a thread has on `path`; every passage when no path is given. */
function passagesOn(thread: ThreadView, path?: string): AnchorView[] {
  return path
    ? thread.anchors.filter((anchor) => anchor.doc_path === repoRel(path))
    : thread.anchors;
}

/**
 * Where a thread is filed: under its first anchored passage (any passage) on `path`. A thread
 * about other documents only, listed here through its summary, goes with the whole document: a
 * passage of another document is no heading for this one. One with no passage at all is filed
 * under its summary sentence.
 */
function filing(thread: ThreadView, path?: string): { quote: string | null; start: number | null } {
  const pool = passagesOn(thread, path);
  const anchor = pool.find((candidate) => candidate.placement === "anchored") ?? pool[0];
  if (anchor) return { quote: anchor.quote, start: anchor.start };
  const elsewhere = thread.anchors.length > 0;
  return { quote: elsewhere ? null : (thread.summary_quote ?? null), start: null };
}

/**
 * The quotes a thread carries besides the one its group shows: its summary sentence and its other
 * passages (on `path` only, when it has passages there).
 */
export function otherQuotes(thread: ThreadView, shown: string | null, path?: string): string[] {
  const local = passagesOn(thread, path);
  const anchors = local.length > 0 ? local : thread.anchors;
  const quotes = [thread.summary_quote, ...anchors.map((anchor) => anchor.quote)];
  const skip = quotes.indexOf(shown);
  return quotes.filter((quote, index): quote is string => quote !== null && index !== skip);
}

type Filed = { thread: ThreadView; quote: string | null; start: number | null };

function passageOrder(a: Filed, b: Filed) {
  // The whole-document group leads; passages follow in reading order, unplaced ones last.
  if ((a.quote === null) !== (b.quote === null)) return a.quote === null ? -1 : 1;
  if (a.start !== b.start) {
    if (a.start === null) return 1;
    if (b.start === null) return -1;
    return a.start - b.start;
  }
  return (a.quote ?? "").localeCompare(b.quote ?? "");
}

function byCreation(a: ThreadView, b: ThreadView) {
  return a.created_at.localeCompare(b.created_at) || a.id.localeCompare(b.id);
}

function passagesOf(filed: Filed[]): PassageGroup[] {
  const groups = new Map<string, PassageGroup>();
  for (const { thread, quote, start } of [...filed].sort(passageOrder)) {
    const key = quote === null ? "document" : `${start ?? ""}\u0000${quote}`;
    const group = groups.get(key) ?? { key, quote, threads: [] };
    group.threads.push(thread);
    groups.set(key, group);
  }
  for (const group of groups.values()) group.threads.sort(byCreation);
  return [...groups.values()];
}

/**
 * Threads grouped by document (by path; one group when `path` is given) and, inside each, by the
 * passage they are about, so threads on the same words read as one conversation under one quote.
 */
export function groupThreads(threads: ThreadView[], path?: string): DocumentGroup[] {
  const documents = new Map<string, { removed: boolean; filed: Filed[] }>();
  for (const thread of threads) {
    const doc = path ? repoRel(path) : thread.doc_path;
    // A thread is filed under its passage on the document it is listed with.
    const entry = documents.get(doc) ?? { removed: false, filed: [] };
    entry.removed ||= thread.placement === "document_removed";
    entry.filed.push({ thread, ...filing(thread, doc) });
    documents.set(doc, entry);
  }
  return [...documents.entries()]
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([doc, { removed, filed }]) => ({ path: doc, removed, passages: passagesOf(filed) }));
}
