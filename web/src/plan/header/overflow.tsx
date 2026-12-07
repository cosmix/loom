import { EllipsisIcon } from "lucide-react";
import { useCallback, useRef, useState, type Ref, type RefObject } from "react";

import {
  HeaderButton,
  HelpButton,
  SettingsButton,
  ThemeButton,
} from "@/plan/header/header-buttons";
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
      <HeaderButton ref={buttonRef} icon={EllipsisIcon} label="More" folded />
    </PopoverTrigger>
  );
}

type MenuRowsProps = Pick<OverflowActions, "onOpenSettings" | "onOpenHelp"> & {
  hosted: boolean;
  /** Closes the menu; `handOff` when a dialog takes the focus, so the menu must not take it back. */
  close: (handOff?: boolean) => void;
  openRoles?: () => void;
  more: RefObject<HTMLButtonElement | null>;
};

/** The menu's rows, in the bar's order: each control with its glyph and its word. */
function MenuRows({ hosted, close, openRoles, more, onOpenSettings, onOpenHelp }: MenuRowsProps) {
  // Settings and Help close the menu first, so the dialog does not open over a live popover.
  const then = (action: () => void) => () => {
    close();
    action();
  };
  return (
    <>
      <Tabs menu onSelect={() => close()} />
      {!hosted && <Presence worded />}
      {openRoles && <RolesButton onClick={openRoles} />}
      {hosted && <InboxControl announce={false} onNavigate={close} />}
      <PersonMenu row returnFocus={more} onChangeNickname={() => close(true)} />
      <ThemeButton worded />
      <SettingsButton onClick={then(onOpenSettings)} />
      <HelpButton onClick={then(onOpenHelp)} />
    </>
  );
}

/** More's ref: the roles dialog and the nickname dialog hand focus back to it when they close. */
function useMoreRef(rolesTrigger?: RefObject<HTMLButtonElement | null>) {
  const more = useRef<HTMLButtonElement | null>(null);
  const setMore = useCallback(
    (node: HTMLButtonElement | null) => {
      more.current = node;
      if (rolesTrigger) rolesTrigger.current = node;
    },
    [rolesTrigger],
  );
  return [more, setMore] as const;
}

/**
 * Below `lg` the header keeps the logo, the place and the activity pill; everything else sits
 * behind this menu (DESIGN.md, Header).
 */
export function Overflow({ onOpenSettings, onOpenHelp, hosted = false, roles }: OverflowActions) {
  const [open, setOpen] = useState(false);
  const openingDialog = useRef(false);
  const [more, moreRef] = useMoreRef(roles?.trigger);
  const close = (handOff = false) => {
    openingDialog.current = handOff;
    setOpen(false);
  };
  const openRoles =
    roles &&
    (() => {
      close(true);
      roles.open();
    });

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <MoreTrigger buttonRef={moreRef} />
      {hosted && <InboxAnnouncement />}
      {/* Portaled out of the header, so it carries the planner root itself. */}
      <PopoverContent
        data-loom-plan
        aria-label="More"
        className="plan-menu plan-overflow"
        onCloseAutoFocus={(event) => {
          if (openingDialog.current) event.preventDefault();
          openingDialog.current = false;
        }}
      >
        <MenuRows
          hosted={hosted}
          close={close}
          openRoles={openRoles}
          more={more}
          onOpenSettings={onOpenSettings}
          onOpenHelp={onOpenHelp}
        />
      </PopoverContent>
    </Popover>
  );
}
