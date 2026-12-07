import { useAtomValue } from "jotai";
import {
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
  type RefObject,
  type SyntheticEvent,
} from "react";

import type { PersonView } from "@/plan/api/schema";
import { presenceHereAtom } from "@/plan/live/presence-atoms";
import { presentPeopleAtom } from "@/plan/members/presence";
import { youAtom } from "@/plan/state/atoms";

import { entryName, mentionEntries, withPresentPeople, type MentionEntry } from "./mention-entries";
import { insertMention, mentionQueryAt, type MentionQuery } from "./mention-text";
import { usePeople } from "./use-people";

type Field = HTMLTextAreaElement;

export type MentionOptions = {
  field: RefObject<Field | null>;
  /** The field's text now: a pick replaces `@partial` in it. */
  text: string;
  /** Whether `@claude` is offered: only where the field may address Claude. */
  claude: boolean;
  /** No list opens, for a field that is read-only while it works. */
  disabled?: boolean;
  /** Where the list sits against the field; it flips when that side has no room. */
  side?: "top" | "bottom";
  /** The text after a pick, and the person it named (nothing for Claude). */
  onPick: (value: string, person?: PersonView) => void;
};

/** The list is open at `query`; `opening` counts openings so answers of an earlier one drop out. */
type Menu = {
  query: MentionQuery | null;
  index: number;
  dismissed: number | null;
  opening: number;
};

const CLOSED: Menu = { query: null, index: 0, dismissed: null, opening: 0 };
const ARROWS: Record<string, number> = { ArrowDown: 1, ArrowUp: -1 };

function sameQuery(a: MentionQuery | null, b: MentionQuery | null): boolean {
  return a?.start === b?.start && a?.end === b?.end && a?.prefix === b?.prefix;
}

/** The menu after the field's text or caret changed: the query it now holds, if any. */
function reopened(held: Menu, found: MentionQuery | null): Menu {
  if (!found) {
    return held.query || held.dismissed !== null ? { ...held, query: null, dismissed: null } : held;
  }
  // An Escape keeps the list shut for that `@` until the caret leaves it.
  if (found.start === held.dismissed) return held.query ? { ...held, query: null } : held;
  if (sameQuery(held.query, found)) return held;
  const again = held.query?.start === found.start && held.query.prefix === found.prefix;
  return {
    query: found,
    index: again ? held.index : 0,
    dismissed: held.dismissed,
    opening: held.query ? held.opening : held.opening + 1,
  };
}

/** The open query and the ways it changes: the field's text or caret, Escape, a blur, the arrows. */
function useMenu(disabled: boolean) {
  const [menu, setMenu] = useState<Menu>(CLOSED);
  return {
    menu,
    close: () => setMenu((held) => (held.query ? { ...held, query: null } : held)),
    dismiss: () =>
      setMenu((held) => ({ ...held, query: null, dismissed: held.query?.start ?? held.dismissed })),
    highlight: (index: number) => setMenu((held) => ({ ...held, index })),
    sync: (element: Field) => {
      if (disabled) return;
      const { value, selectionStart: from, selectionEnd: to } = element;
      const found = from === null ? null : mentionQueryAt(value, from, to ?? from);
      setMenu((held) => reopened(held, found));
    },
  };
}

/** The rows for the open query and whether the list shows: an empty one with a space says nothing. */
function useRows(menu: Menu, claude: boolean) {
  const here = useAtomValue(presentPeopleAtom);
  const you = useAtomValue(youAtom)?.person?.id ?? null;
  const prefix = menu.query?.prefix.trim() ?? "";
  const present = useAtomValue(presenceHereAtom);
  const lookup = usePeople(menu.query ? menu.opening : null, prefix);
  // Who is in this feature is named even when the lookup is empty, capped or failed.
  const people = useMemo(() => withPresentPeople(lookup.people, present), [lookup.people, present]);
  const entries = useMemo(
    () => mentionEntries({ prefix, people, claude, here, you }),
    [prefix, people, claude, here, you],
  );
  // With a space in it the query is likely ordinary text after an `@`: no match then shows nothing.
  const quiet = entries.length === 0 && lookup.status === "ready" && /\s/u.test(prefix);
  return {
    entries,
    status: lookup.status,
    visible: menu.query !== null && !quiet,
    active: Math.min(menu.index, entries.length - 1),
  };
}

/** A pick's text lands in the field, then the caret goes after the inserted name. */
function useCaretAfterPick(field: RefObject<Field | null>, text: string) {
  const placed = useRef<{ value: string; at: number } | null>(null);
  useLayoutEffect(() => {
    const caret = placed.current;
    placed.current = null;
    if (caret?.value === text) field.current?.setSelectionRange(caret.at, caret.at);
  }, [text, field]);
  return (value: string, at: number) => {
    placed.current = { value, at };
  };
}

type Keys = {
  visible: boolean;
  open: boolean;
  entries: MentionEntry[];
  active: number;
  pick: (entry: MentionEntry) => void;
  dismiss: () => void;
  highlight: (index: number) => void;
};

/** Whether the list took the key: Escape, the arrows, Enter and Tab (never with a modifier). */
function handleKey(event: KeyboardEvent, keys: Keys): boolean {
  const { visible, open, entries, active } = keys;
  if (!visible || event.nativeEvent.isComposing) return false;
  if (event.key === "Escape") {
    // Stopped here so the dialog or sheet around the field stays open.
    event.stopPropagation();
    keys.dismiss();
  } else if (!open || event.shiftKey || event.ctrlKey || event.metaKey || event.altKey) {
    return false;
  } else if (event.key === "Enter" || event.key === "Tab") {
    keys.pick(entries[active]);
  } else if (event.key in ARROWS) {
    keys.highlight((active + ARROWS[event.key] + entries.length) % entries.length);
  } else return false;
  event.preventDefault();
  return true;
}

/**
 * The mention list's state for one text field: the `@partial` at the caret, the rows for it, the
 * highlighted row, and the keys. The field keeps focus throughout; it is a text box that names the
 * open list with `aria-controls` and its highlighted row with `aria-activedescendant`. A consumer
 * spreads `fieldProps` on the field, calls `sync` after each change, offers keys to `onKeyDown`
 * first, and renders `<MentionList menu={…} />`.
 */
export function useMentions(options: MentionOptions) {
  const { field, text, claude, disabled = false, side = "bottom", onPick } = options;
  const { menu, close, dismiss, highlight, sync } = useMenu(disabled);
  const { entries, status, visible, active } = useRows(menu, claude);
  const id = useId();
  const placeCaret = useCaretAfterPick(field, text);
  const open = visible && entries.length > 0;

  const pick = (entry: MentionEntry) => {
    if (!menu.query) return;
    const done = insertMention(text, menu.query, entryName(entry));
    placeCaret(done.value, done.caret);
    onPick(done.value, entry.kind === "person" ? entry.person : undefined);
    close();
    field.current?.focus();
  };
  const keys = { visible, open, entries, active, pick, dismiss, highlight };
  return {
    field,
    side,
    id,
    entries,
    active,
    status,
    visible,
    pick,
    dismiss,
    highlight,
    sync,
    onKeyDown: (event: KeyboardEvent) => handleKey(event, keys),
    fieldProps: {
      "aria-autocomplete": "list" as const,
      "aria-controls": open ? id : undefined,
      "aria-activedescendant": open ? `${id}-${active}` : undefined,
      onBlur: close,
      // A caret moved by key or click re-reads the `@` it is in (typing goes through `sync`).
      onSelect: (event: SyntheticEvent<Field>) => {
        if (menu.query) sync(event.currentTarget);
      },
    },
  };
}

export type Mentions = ReturnType<typeof useMentions>;
