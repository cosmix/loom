import { DropdownMenu } from "radix-ui";
import { useRef, useState, type ReactNode } from "react";

import { Button } from "@/components/ui/button";
import type { FindingGroup } from "@/plan/api/schema-trace";
import { Untrusted } from "@/plan/chat/visible-controls";

import { BULK_MAX } from "./findings-actions";

import "./findings-overlays.css";

// The page's dropdown menus: a button that opens one, and the "move to a group" items the row
// menu and the selection bar share.

/** Says that an item moves focus elsewhere, and answers the button that takes it back later. */
export type HandOff = () => HTMLElement | null;

export function ActionMenu(props: {
  /** The accessible name of a button drawn as a glyph alone. */
  label?: string;
  /** What the button draws: a glyph, or words. */
  face: ReactNode;
  blocked: boolean;
  /** The element that says why the button is blocked. */
  describedBy: string;
  children: (handOff: HandOff) => ReactNode;
}) {
  const { label, face, blocked, describedBy, children } = props;
  const [open, setOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const handedOff = useRef(false);
  const handOff: HandOff = () => {
    handedOff.current = true;
    return trigger.current;
  };
  return (
    <DropdownMenu.Root
      modal={false}
      open={open && !blocked}
      onOpenChange={(next) => setOpen(next && !blocked)}
    >
      <DropdownMenu.Trigger asChild>
        <Button
          ref={trigger}
          type="button"
          size="sm"
          data-look="quiet"
          data-icon-only={label === undefined ? undefined : ""}
          className="plan-button aria-disabled:cursor-not-allowed aria-disabled:opacity-50"
          aria-label={label}
          aria-disabled={blocked || undefined}
          aria-describedby={blocked ? describedBy : undefined}
        >
          {face}
        </Button>
      </DropdownMenu.Trigger>
      <DropdownMenu.Portal>
        <DropdownMenu.Content
          className="findings-menu"
          data-loom-plan=""
          align="end"
          sideOffset={4}
          onCloseAutoFocus={(event) => {
            // An item that opened a dialog or the chat keeps focus there.
            if (handedOff.current) event.preventDefault();
            handedOff.current = false;
          }}
        >
          {children(handOff)}
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  );
}

/**
 * Every group by title, then "New group…". A destination that would pass the group's limit is
 * disabled: the server refuses such a move as a whole.
 */
export function MoveItems(props: {
  ids: readonly string[];
  groups: readonly FindingGroup[];
  onPick: (group: string) => void;
  onNew: () => void;
}) {
  const { ids, groups, onPick, onNew } = props;
  return (
    <>
      {groups.map((group) => {
        const held = new Set(group.members);
        const full = held.size + ids.filter((id) => !held.has(id)).length > BULK_MAX;
        return (
          <DropdownMenu.Item key={group.id} disabled={full} onSelect={() => onPick(group.id)}>
            <Untrusted text={group.title} />
            {full && <span className="findings-menu__hint">Would pass {BULK_MAX}</span>}
          </DropdownMenu.Item>
        );
      })}
      {groups.length > 0 && <DropdownMenu.Separator className="findings-menu__rule" />}
      <DropdownMenu.Item onSelect={onNew}>New group…</DropdownMenu.Item>
    </>
  );
}
