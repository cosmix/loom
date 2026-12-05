import { atom, useAtom } from "jotai";
import { useEffect, useId, useMemo, type KeyboardEvent, type RefObject } from "react";

import { apiGet } from "@/plan/api/client";
import { peopleViewSchema, type PersonView } from "@/plan/api/schema";
import { Untrusted } from "./visible-controls";

type Query = { start: number; end: number; prefix: string };
type Entry = { kind: "claude" } | { kind: "person"; person: PersonView };

function queryAt(text: string, cursor: number): Query | null {
  const match = /(?:^|[^\p{L}\p{N}_@])@([^\s@]*)$/u.exec(text.slice(0, cursor));
  if (!match) return null;
  const prefix = match[1];
  const rest = /^[^\s@]*/u.exec(text.slice(cursor))?.[0] ?? "";
  return { start: cursor - prefix.length - 1, end: cursor + rest.length, prefix };
}

function stillMentioned(text: string, name: string): boolean {
  const word = /[\p{L}\p{N}_]/u;
  return text.split("@").some((tail, index, parts) => {
    if (index === 0 || !tail.startsWith(name)) return false;
    return (
      !word.test(Array.from(parts[index - 1]).at(-1) ?? "") &&
      !word.test(Array.from(tail.slice(name.length))[0] ?? "")
    );
  });
}

export function pickedMentionIds(text: string, people: PersonView[]): string[] {
  return people.filter((person) => stillMentioned(text, person.display_name)).map(({ id }) => id);
}

function useMentionEntries(prefix: string | null, canAddress: boolean): Entry[] {
  const state = useMemo(() => atom<{ prefix: string; people: PersonView[] } | null>(null), []);
  const [results, setResults] = useAtom(state);
  useEffect(() => {
    if (prefix === null) return;
    const controller = new AbortController();
    const path = `/api/people?${new URLSearchParams({ q: prefix })}`;
    void apiGet(path, peopleViewSchema, controller.signal).then((result) => {
      if (!controller.signal.aborted && result.ok)
        setResults({ prefix, people: result.value.people });
    });
    return () => controller.abort();
  }, [prefix, setResults]);
  if (prefix === null) return [];
  const entries: Entry[] = [];
  if (canAddress && "claude".startsWith(prefix.toLowerCase())) entries.push({ kind: "claude" });
  if (results?.prefix === prefix) {
    for (const person of results.people) entries.push({ kind: "person", person });
  }
  return entries;
}

export function useRoomMentions(
  text: string,
  canAddress: boolean,
  box: RefObject<HTMLTextAreaElement | null>,
  replace: (value: string, person?: PersonView) => void,
) {
  const menu = useMemo(
    () => atom<{ query: Query | null; index: number }>({ query: null, index: 0 }),
    [],
  );
  const [{ query, index }, setMenu] = useAtom(menu);
  const id = useId();
  const entries = useMentionEntries(query?.prefix ?? null, canAddress);
  const active = Math.min(index, entries.length - 1);
  const close = () => setMenu({ query: null, index: 0 });
  const pick = (entry: Entry) => {
    if (!query) return;
    const person = entry.kind === "person" ? entry.person : undefined;
    const tail = text.slice(query.end);
    const space = /^\s/u.test(tail) ? "" : " ";
    const mention = `@${person?.display_name ?? "claude"}${space}`;
    replace(text.slice(0, query.start) + mention + tail, person);
    close();
    const cursor = query.start + mention.length;
    box.current?.focus();
    requestAnimationFrame(() => box.current?.setSelectionRange(cursor, cursor));
  };
  const search = (value: string, cursor: number) =>
    setMenu({ query: queryAt(value, cursor), index: 0 });
  return {
    id,
    entries,
    active,
    pick,
    close,
    search,
    onKeyDown: (event: KeyboardEvent) => {
      if (!query || event.nativeEvent.isComposing || event.shiftKey) return false;
      if (event.key === "Escape") close();
      else if (!entries.length) return false;
      else if (event.key === "Enter") pick(entries[active]);
      else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        const offset = event.key === "ArrowDown" ? 1 : -1;
        setMenu({ query, index: (active + offset + entries.length) % entries.length });
      } else return false;
      event.preventDefault();
      return true;
    },
  };
}

export function MentionList({ menu }: { menu: ReturnType<typeof useRoomMentions> }) {
  if (menu.entries.length === 0) return null;
  return (
    <div id={menu.id} role="listbox" aria-label="Mentions" className="chat-room-mentions">
      {menu.entries.map((entry, index) => (
        <button
          key={entry.kind === "claude" ? "claude" : `person:${entry.person.id}`}
          id={`${menu.id}-${index}`}
          type="button"
          role="option"
          tabIndex={-1}
          aria-selected={index === menu.active}
          onMouseDown={(event) => event.preventDefault()}
          onClick={() => menu.pick(entry)}
        >
          {entry.kind === "claude" ? (
            "claude"
          ) : (
            <Untrusted
              text={[entry.person.display_name, entry.person.email].filter(Boolean).join(" · ")}
            />
          )}
        </button>
      ))}
    </div>
  );
}
