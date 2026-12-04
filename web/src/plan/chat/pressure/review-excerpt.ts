import { atom } from "jotai";
import { useAtomValue, useStore } from "jotai/react";
import { useEffect } from "react";

import { apiGet } from "@/plan/api/client";
import { docViewSchema } from "@/plan/api/schema-files";
import { docRel } from "@/plan/files/address";
import type { Store } from "@/state/store";

/** The most of a review's first lines the rail quotes. */
const EXCERPT_CHARS = 280;

/** What each review read so far said first, by read key; null when it has no words to quote. */
const excerptsAtom = atom<Record<string, string | null>>({});
/** The keys a store has asked for, so a review is requested once however often its stop mounts. */
const asked = new WeakMap<Store, Set<string>>();

/** A line that is structure, not words: a heading, a rule, a table row, a comment, a quote mark. */
const STRUCTURE = /^(#{1,6}\s|[-=*_]{3,}$|\||<!--|>)/;
const LIST_ITEM = /^([-*+]|\d+[.)])\s+/;

/**
 * The first paragraph or list item of a review, as plain words: front matter, headings, rules,
 * tables and fenced blocks are passed over, and the list marker and the emphasis marks are dropped.
 */
export function reviewExcerpt(markdown: string): string | null {
  const lines = markdown.split(/\r?\n/).map((line) => line.trim());
  const start = lines[0] === "---" ? lines.indexOf("---", 1) + 1 : 0;
  let fenced = false;
  const words: string[] = [];
  for (const line of lines.slice(start)) {
    const fence = line.startsWith("```") || line.startsWith("~~~");
    if (fence) fenced = !fenced;
    const passed = fence || fenced || line === "" || STRUCTURE.test(line);
    // The block ends at the first line that is not its words, or at the next list item.
    if (words.length > 0 && (passed || LIST_ITEM.test(line))) break;
    if (!passed) words.push(line);
  }
  const text = words
    .join(" ")
    .replace(LIST_ITEM, "")
    .replace(/\*\*|__|`/g, "")
    .trim();
  if (text === "") return null;
  // Cut by code point: a surrogate pair is never split.
  const chars = Array.from(text);
  return chars.length > EXCERPT_CHARS
    ? `${chars
        .slice(0, EXCERPT_CHARS - 1)
        .join("")
        .trimEnd()}…`
    : text;
}

/** The review's first words (null when it has none); `undefined` when the file could not be read. */
async function readExcerpt(path: string): Promise<string | null | undefined> {
  try {
    const result = await apiGet(`/api/doc?path=${encodeURIComponent(docRel(path))}`, docViewSchema);
    return result.ok ? reviewExcerpt(result.value.text) : undefined;
  } catch {
    return undefined;
  }
}

/**
 * The first lines of the review at `path`, read once per `key` and store; null until it is read
 * and when it cannot be (a stop that mounts later tries again). Nothing is requested while `read` is false (the file no longer holds
 * that round's review), and what an earlier read found stays.
 */
export function useReviewExcerpt(path: string, key: string, read: boolean): string | null {
  const store = useStore();
  const excerpts = useAtomValue(excerptsAtom);
  useEffect(() => {
    const keys = asked.get(store) ?? new Set<string>();
    asked.set(store, keys);
    if (!read || keys.has(key)) return;
    keys.add(key);
    void readExcerpt(path).then((excerpt) => {
      // A failed read is asked again by the next stop that mounts for this key.
      if (excerpt === undefined) keys.delete(key);
      else store.set(excerptsAtom, (held) => ({ ...held, [key]: excerpt }));
    });
  }, [store, path, key, read]);
  return excerpts[key] ?? null;
}
