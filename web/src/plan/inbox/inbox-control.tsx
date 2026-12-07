import { useAtomValue } from "jotai/react";
import { Inbox } from "lucide-react";
import { useState } from "react";

import { HeaderButton } from "@/plan/header/header-buttons";
import { Popover, PopoverTrigger } from "@/plan/header/popover";
import { Count } from "@/plan/ui/count";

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
  folded,
  onNavigate,
}: {
  announce?: boolean;
  /** Glyph alone, the unread count still beside it (DESIGN.md, Header). */
  folded?: boolean;
  onNavigate?: (focusPlace: boolean) => void;
}) {
  const { unread } = useAtomValue(inboxSummaryAtom);
  const [open, setOpen] = useState(false);
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <HeaderButton
          icon={Inbox}
          label="Inbox"
          aria-label={unread > 0 ? `Inbox, ${unread} unread` : "Inbox"}
          folded={folded}
        >
          {unread > 0 && <Count>{unread}</Count>}
        </HeaderButton>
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
