import { useAtomValue } from "jotai/react";
import { useState } from "react";

import { Button } from "@/components/ui/button";
import { Popover, PopoverTrigger } from "@/plan/header/popover";

import { InboxPopover } from "./inbox-popover";
import { inboxSummaryAtom } from "./state";

export function InboxAnnouncement() {
  const { unread } = useAtomValue(inboxSummaryAtom);
  return (
    <span className="sr-only" aria-live="polite" aria-atomic="true">
      {unread > 0 ? `${unread} unread in Inbox` : "No unread items in Inbox"}
    </span>
  );
}

/**
 * Inside the header's More menu (`announce` off) the trigger sits above the menu's own padding, so
 * the default 6px gap would draw the inbox over the menu's lower edge; this one clears it.
 */
const OVERFLOW_GAP = 18;

export function InboxControl({
  announce = true,
  onNavigate,
}: {
  announce?: boolean;
  onNavigate?: (focusPlace: boolean) => void;
}) {
  const { unread } = useAtomValue(inboxSummaryAtom);
  const [open, setOpen] = useState(false);
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <Button
          type="button"
          variant="ghost"
          data-look="quiet"
          className="plan-button"
          aria-label={unread > 0 ? `Inbox, ${unread} unread` : "Inbox"}
        >
          Inbox
          {unread > 0 && (
            <span className="rounded-full bg-muted px-1.5 text-foreground tabular-nums">
              {unread}
            </span>
          )}
        </Button>
      </PopoverTrigger>
      {announce && <InboxAnnouncement />}
      {open && (
        <InboxPopover
          sideOffset={announce ? undefined : OVERFLOW_GAP}
          onNavigate={(focusPlace) => {
            setOpen(false);
            onNavigate?.(focusPlace);
          }}
        />
      )}
    </Popover>
  );
}
