import { atom } from "jotai";
import { useAtomValue, useSetAtom } from "jotai/react";
import { LogOut, PenLine, Users } from "lucide-react";
import { useRef, useState, type Ref, type RefObject } from "react";

import { Button } from "@/components/ui/button";
import type { HostedView, PersonView } from "@/plan/api/schema";
import { Untrusted, visibleControls } from "@/plan/chat/visible-controls";
import { HeaderButton } from "@/plan/header/header-buttons";
import { Popover, PopoverContent, PopoverTrigger } from "@/plan/header/popover";
import { NO_COLOUR, PersonTag, RingedAvatar } from "@/plan/live/person-avatar";
import { personColour, presenceByFeatureAtom } from "@/plan/live/presence-atoms";
import { PeopleDialog } from "@/plan/members/people-dialog";
import { serverInfoAtom, youAtom } from "@/plan/state/atoms";

import { PointerSwitches } from "./pointer-switches";

import "./person-menu.css";

export const nicknameDialogOpenAtom = atom(false);

/**
 * The control focus goes back to when the nickname dialog closes. The dialog has no trigger of its
 * own (the account menu closes as it opens), so whoever opens it names the element here.
 */
export const nicknameReturnFocusAtom = atom<RefObject<HTMLElement | null> | null>(null);

/** Your colour on the feature you are in, as the others see it; null away from a feature. */
export function useOwnColour(personId: string | undefined): string | null {
  const byFeature = useAtomValue(presenceByFeatureAtom);
  if (!personId) return null;
  for (const [feature, entries] of byFeature) {
    if (entries.some(({ person }) => person === personId)) return personColour(feature, personId);
  }
  return null;
}

function AccountTrigger({
  person,
  colour,
  buttonRef,
  folded,
  row,
}: {
  person: PersonView;
  colour: string | null;
  buttonRef: Ref<HTMLButtonElement>;
  folded: boolean;
  row: boolean;
}) {
  const name = `${visibleControls(person.display_name)}, Account menu`;
  return (
    <PopoverTrigger asChild>
      <HeaderButton
        ref={buttonRef}
        className="people-account-trigger"
        aria-label={name}
        tip={name}
        // A menu row's avatar stands in the 16px glyph column, its ring in the row's padding.
        lead={<RingedAvatar person={person} colour={colour ?? NO_COLOUR} size={row ? 16 : 28} />}
        label={<Untrusted text={person.display_name} />}
        folded={folded}
      />
    </PopoverTrigger>
  );
}

function AccountIdentity({
  person,
  colour,
  open,
}: {
  person: PersonView;
  colour: string | null;
  open: boolean;
}) {
  return (
    <PersonTag
      avatar={<RingedAvatar person={person} colour={colour ?? NO_COLOUR} size={44} />}
      name={person.display_name}
    >
      {open ? (
        <span className="people-account-note">
          Everyone with the link sees you by this nickname.
        </span>
      ) : (
        person.email && (
          <span className="people-account-note">
            <Untrusted text={person.email} />
          </span>
        )
      )}
    </PersonTag>
  );
}

function AccountActions({ hosted, onAction }: { hosted: HostedView; onAction: () => void }) {
  const action = (
    <Button
      type="button"
      variant="ghost"
      data-look="quiet"
      className="plan-button plan-menu-row"
      aria-haspopup="dialog"
      onClick={onAction}
    >
      {hosted.open ? <PenLine aria-hidden="true" /> : <Users aria-hidden="true" />}
      {hosted.open ? "Change nickname" : "People"}
    </Button>
  );
  if (hosted.open || !hosted.sign_out_url)
    return <div className="people-account-actions">{action}</div>;

  return (
    <ul className="people-account-actions">
      <li>{action}</li>
      <li>
        <Button asChild variant="ghost" data-look="quiet" className="plan-button plan-menu-row">
          <a href={hosted.sign_out_url}>
            <LogOut aria-hidden="true" />
            Sign out
          </a>
        </Button>
      </li>
    </ul>
  );
}

/** The menu's popover: who you are, what you can do about it, and the pointer switches. */
function AccountPanel(props: {
  person: PersonView;
  colour: string | null;
  hosted: HostedView;
  onAction: () => void;
  /** Set once an action hands the focus to its own dialog, which the popover must not undo. */
  handedOff: RefObject<boolean>;
}) {
  const { person, colour, hosted, onAction, handedOff } = props;
  return (
    <PopoverContent
      data-loom-plan
      aria-label="Account"
      className="people-account"
      onCloseAutoFocus={(event) => {
        if (handedOff.current) event.preventDefault();
        handedOff.current = false;
      }}
    >
      <AccountIdentity person={person} colour={colour} open={hosted.open} />
      <AccountActions hosted={hosted} onAction={onAction} />
      <PointerSwitches />
    </PopoverContent>
  );
}

type PersonMenuProps = {
  /** The avatar alone, with the name as its tooltip (DESIGN.md, Header). */
  folded?: boolean;
  /** Drawn as a row of the More menu. */
  row?: boolean;
  onChangeNickname?: () => void;
  /** Where focus returns after the nickname dialog when this menu's own trigger is gone (the narrow overflow menu). */
  returnFocus?: RefObject<HTMLElement | null>;
};

/**
 * The menu's state and its one action. Open mode renames you; signed-in mode opens the people
 * list. Either dialog takes focus itself and returns it to the trigger (or `returnFocus`) when it
 * closes, so the popover must not focus the trigger on its way out (`handedOff`).
 */
function useAccountMenu(
  openMode: boolean,
  { onChangeNickname, returnFocus }: Pick<PersonMenuProps, "onChangeNickname" | "returnFocus">,
) {
  const setNicknameDialogOpen = useSetAtom(nicknameDialogOpenAtom);
  const setReturnFocus = useSetAtom(nicknameReturnFocusAtom);
  const [open, setOpen] = useState(false);
  const [peopleOpen, setPeopleOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const handedOff = useRef(false);
  const act = () => {
    handedOff.current = true;
    setOpen(false);
    if (!openMode) setPeopleOpen(true);
    else {
      setReturnFocus(returnFocus ?? trigger);
      onChangeNickname?.();
      setNicknameDialogOpen(true);
    }
  };
  return { open, setOpen, peopleOpen, setPeopleOpen, trigger, handedOff, act };
}

/**
 * Your own avatar's menu: who you are here and in which colour, renaming yourself (open mode) or
 * the people list (signed-in mode), and the two pointer switches with their state at rest.
 */
export function PersonMenu({ folded = false, row = false, ...nav }: PersonMenuProps) {
  const server = useAtomValue(serverInfoAtom);
  const you = useAtomValue(youAtom) ?? server?.you;
  const colour = useOwnColour(you?.person?.id);
  const menu = useAccountMenu(server?.hosted?.open === true, nav);
  if (!server?.hosted || !you?.person) return null;
  const { open, setOpen, peopleOpen, setPeopleOpen, trigger, handedOff, act } = menu;
  return (
    <>
      <Popover open={open} onOpenChange={setOpen}>
        <AccountTrigger
          person={you.person}
          colour={colour}
          buttonRef={trigger}
          folded={folded}
          row={row}
        />
        <AccountPanel
          person={you.person}
          colour={colour}
          hosted={server.hosted}
          onAction={act}
          handedOff={handedOff}
        />
      </Popover>
      {peopleOpen && !server.hosted.open && (
        <PeopleDialog
          onClose={() => setPeopleOpen(false)}
          restoreFocus={() => trigger.current?.focus()}
        />
      )}
    </>
  );
}
