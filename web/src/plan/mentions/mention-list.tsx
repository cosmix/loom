import { useAtomValue } from "jotai";
import { Popover as PopoverPrimitive } from "radix-ui";
import { useEffect } from "react";

import { Untrusted } from "@/plan/chat/visible-controls";
import { PresenceAvatar } from "@/plan/live/person-avatar";
import { roleFeatureAtom } from "@/plan/members/role-atoms";

import { entryKey, type MentionEntry } from "./mention-entries";
import type { Mentions } from "./use-mentions";

import "./mentions.css";

const AVATAR = 20;

/** The muted word after a name: who this is to the reader, else their email. */
function hintOf(entry: MentionEntry): string {
  if (entry.kind === "claude") return "ask in this chat";
  if (entry.you) return "you";
  if (entry.here) return "here now";
  return entry.person.email ?? "";
}

function MentionRow({
  entry,
  feature,
  ...row
}: {
  entry: MentionEntry;
  feature: string;
  id: string;
  selected: boolean;
  onPick: () => void;
  onHover: () => void;
}) {
  const claude = entry.kind === "claude";
  const name = claude ? "Claude" : entry.person.display_name;
  return (
    <div
      id={row.id}
      role="option"
      aria-selected={row.selected}
      className="mentions-row"
      // The field keeps the focus: a press on a row must not move it.
      onMouseDown={(event) => event.preventDefault()}
      onMouseMove={row.onHover}
      onClick={row.onPick}
    >
      <PresenceAvatar
        feature={feature}
        personId={claude ? "" : entry.person.id}
        name={name}
        avatar={claude ? null : entry.person.avatar}
        size={AVATAR}
      />
      <span className="mentions-name">
        <Untrusted text={name} />
      </span>
      <span className="sr-only"> · </span>
      <span className="mentions-hint">
        <Untrusted text={hintOf(entry)} />
      </span>
    </div>
  );
}

/** What stands in for rows: the lookup is on its way, failed, or found no one. */
function Note({ menu }: { menu: Mentions }) {
  if (menu.entries.length > 0 && menu.status !== "failed") return null;
  if (menu.status === "loading" && menu.entries.length === 0) return <p>Looking up people…</p>;
  if (menu.status === "failed") return <p>Could not look up people</p>;
  return menu.entries.length === 0 ? <p>No one matches</p> : null;
}

/** The highlighted row stays in view as the arrows move through a list that scrolls. */
function useKeepActiveInView(menu: Mentions) {
  const { id, active } = menu;
  useEffect(() => {
    document.getElementById(`${id}-${active}`)?.scrollIntoView?.({ block: "nearest" });
  }, [id, active]);
}

function MentionPopup({ menu }: { menu: Mentions }) {
  const feature = useAtomValue(roleFeatureAtom) ?? "";
  useKeepActiveInView(menu);
  return (
    <PopoverPrimitive.Portal>
      <PopoverPrimitive.Content
        role="presentation"
        data-slot="popover-content"
        className="mentions-popup"
        side={menu.side}
        align="start"
        sideOffset={6}
        collisionPadding={8}
        onOpenAutoFocus={(event) => event.preventDefault()}
        onCloseAutoFocus={(event) => event.preventDefault()}
        // The field's own Escape handler closes the list and keeps the dialog around it open.
        onEscapeKeyDown={(event) => event.preventDefault()}
        // A press in the field moves the caret: the field re-reads its `@`, so the list stays.
        onInteractOutside={(event) => {
          if (menu.field.current?.contains(event.target as Node)) event.preventDefault();
        }}
      >
        {menu.entries.length > 0 && (
          <div id={menu.id} role="listbox" aria-label="Mentions" className="mentions-rows">
            {menu.entries.map((entry, index) => (
              <MentionRow
                key={entryKey(entry)}
                entry={entry}
                feature={feature}
                id={`${menu.id}-${index}`}
                selected={index === menu.active}
                onPick={() => menu.pick(entry)}
                onHover={() => index !== menu.active && menu.highlight(index)}
              />
            ))}
          </div>
        )}
        <div className="mentions-note" aria-live="polite">
          <Note menu={menu} />
        </div>
        {menu.entries.length > 0 && (
          <p className="mentions-keys" aria-hidden="true">
            Tab or Enter to insert · Esc to close
          </p>
        )}
      </PopoverPrimitive.Content>
    </PopoverPrimitive.Portal>
  );
}

/**
 * The people (and, where the field may address it, Claude) an `@` in the text can name. It floats
 * in a portal, so no scroll box or clip around the field cuts it, and Radix places it against the
 * field (on the side `menu.side` names, flipped when that side has no room, held inside the
 * viewport). The field keeps the focus.
 */
export function MentionList({ menu }: { menu: Mentions }) {
  if (!menu.visible) return null;
  return (
    <PopoverPrimitive.Root open onOpenChange={(open) => !open && menu.dismiss()}>
      <PopoverPrimitive.Anchor virtualRef={menu.field} hidden />
      <MentionPopup menu={menu} />
    </PopoverPrimitive.Root>
  );
}
