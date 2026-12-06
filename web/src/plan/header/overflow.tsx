import { EllipsisIcon } from "lucide-react";
import { useCallback, useRef, useState, type Ref, type RefObject } from "react";

import { ThemeToggle } from "@/aurora-ui/theme/ThemeToggle";
import { Button } from "@/components/ui/button";
import { HelpButton, SettingsButton } from "@/plan/header/header-buttons";
import { PersonMenu } from "@/plan/header/person-menu";
import { Popover, PopoverContent, PopoverTrigger } from "@/plan/header/popover";
import { Presence } from "@/plan/header/presence";
import { Tabs } from "@/plan/header/tabs";
import { InboxAnnouncement, InboxControl } from "@/plan/inbox/inbox-control";
import { RolesButton } from "@/plan/members/roles-button";

type OverflowActions = {
  onOpenSettings: () => void;
  onOpenHelp: () => void;
  hosted?: boolean;
  roles?: { open: () => void; trigger: RefObject<HTMLButtonElement | null> };
};

function MoreTrigger({ buttonRef }: { buttonRef?: Ref<HTMLButtonElement> }) {
  return (
    <PopoverTrigger asChild>
      <Button
        ref={buttonRef}
        variant="ghost"
        size="icon-sm"
        data-look="quiet"
        className="plan-button"
        aria-label="More"
      >
        <EllipsisIcon aria-hidden="true" />
      </Button>
    </PopoverTrigger>
  );
}

/**
 * Below `lg` the header keeps the logo, identity and activity pill; everything else sits behind
 * this menu. Settings and Help close it first so the dialog does not open over a live popover.
 */
export function Overflow({ onOpenSettings, onOpenHelp, hosted = false, roles }: OverflowActions) {
  const [open, setOpen] = useState(false);
  const openingDialog = useRef(false);
  // Both the roles dialog and the nickname dialog hand focus back to this trigger when they close.
  const more = useRef<HTMLButtonElement | null>(null);
  const rolesTrigger = roles?.trigger;
  const moreRef = useCallback(
    (node: HTMLButtonElement | null) => {
      more.current = node;
      if (rolesTrigger) rolesTrigger.current = node;
    },
    [rolesTrigger],
  );
  const then = (action: () => void) => () => {
    setOpen(false);
    action();
  };
  const openRoles =
    roles &&
    then(() => {
      openingDialog.current = true;
      roles.open();
    });

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <MoreTrigger buttonRef={moreRef} />
      {hosted && <InboxAnnouncement />}
      {/* Portaled out of the header, so it carries the planner root and touch-size class itself. */}
      <PopoverContent
        data-loom-plan
        aria-label="More"
        className="header-controls plan-overflow"
        onCloseAutoFocus={(event) => {
          if (openingDialog.current) event.preventDefault();
          openingDialog.current = false;
        }}
      >
        <Tabs onSelect={() => setOpen(false)} />
        <div className="plan-overflow-row">
          {hosted ? (
            <InboxControl
              announce={false}
              onNavigate={(focusPlace) => {
                openingDialog.current = focusPlace;
                setOpen(false);
              }}
            />
          ) : (
            <Presence />
          )}
          {openRoles && <RolesButton onClick={openRoles} />}
          <PersonMenu
            returnFocus={more}
            onChangeNickname={() => {
              openingDialog.current = true;
              setOpen(false);
            }}
          />
          <ThemeToggle />
          <SettingsButton onClick={then(onOpenSettings)} />
          <HelpButton onClick={then(onOpenHelp)} />
        </div>
      </PopoverContent>
    </Popover>
  );
}
