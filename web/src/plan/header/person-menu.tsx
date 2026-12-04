import { atom } from "jotai";
import { useAtomValue, useSetAtom } from "jotai/react";
import { useRef, useState, type Ref } from "react";

import { Button } from "@/components/ui/button";
import type { HostedView, PersonView } from "@/plan/api/schema";
import { Untrusted } from "@/plan/chat/visible-controls";
import { Popover, PopoverContent, PopoverTrigger } from "@/plan/header/popover";
import { PersonAvatar } from "@/plan/members/level-row";
import { PeopleDialog } from "@/plan/members/people-dialog";
import { serverInfoAtom, youAtom } from "@/plan/state/atoms";

export const nicknameDialogOpenAtom = atom(false);

function AccountTrigger({
  person,
  buttonRef,
}: {
  person: PersonView;
  buttonRef: Ref<HTMLButtonElement>;
}) {
  return (
    <PopoverTrigger asChild>
      <Button
        ref={buttonRef}
        type="button"
        variant="ghost"
        data-look="quiet"
        className="plan-button"
        aria-label="Account menu"
      >
        <PersonAvatar key={person.avatar} person={person} />
        <span className="max-w-28 truncate">
          <Untrusted text={person.display_name} />
        </span>
      </Button>
    </PopoverTrigger>
  );
}

function AccountIdentity({ person }: { person: PersonView }) {
  return (
    <div className="wrap-anywhere px-2">
      <div className="font-medium">
        <Untrusted text={person.display_name} />
      </div>
      {person.email && (
        <div className="plan-fine text-muted-foreground">
          <Untrusted text={person.email} />
        </div>
      )}
    </div>
  );
}

function AccountActions({ hosted, onAction }: { hosted: HostedView; onAction: () => void }) {
  return (
    <ul className="flex flex-col gap-1">
      <li>
        <Button
          type="button"
          variant="ghost"
          data-look="quiet"
          className="plan-button"
          aria-haspopup={hosted.open ? undefined : "dialog"}
          onClick={onAction}
        >
          {hosted.open ? "Change nickname" : "People"}
        </Button>
      </li>
      {!hosted.open && hosted.sign_out_url && (
        <li>
          <Button asChild variant="ghost" data-look="quiet" className="plan-button">
            <a href={hosted.sign_out_url}>Sign out</a>
          </Button>
        </li>
      )}
    </ul>
  );
}

export function PersonMenu({ onChangeNickname }: { onChangeNickname?: () => void }) {
  const server = useAtomValue(serverInfoAtom);
  const you = useAtomValue(youAtom) ?? server?.you;
  const setNicknameDialogOpen = useSetAtom(nicknameDialogOpenAtom);
  const [open, setOpen] = useState(false);
  const [peopleOpen, setPeopleOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const openingPeople = useRef(false);
  if (!server?.hosted || !you?.person) return null;

  const changeNickname = () => {
    setOpen(false);
    onChangeNickname?.();
    setNicknameDialogOpen(true);
  };
  const openPeople = () => {
    openingPeople.current = true;
    setOpen(false);
    setPeopleOpen(true);
  };

  return (
    <>
      <Popover open={open} onOpenChange={setOpen}>
        <AccountTrigger person={you.person} buttonRef={trigger} />
        <PopoverContent
          data-loom-plan
          aria-label="Account"
          onCloseAutoFocus={(event) => {
            if (openingPeople.current) event.preventDefault();
            openingPeople.current = false;
          }}
        >
          <AccountIdentity person={you.person} />
          <AccountActions
            hosted={server.hosted}
            onAction={server.hosted.open ? changeNickname : openPeople}
          />
        </PopoverContent>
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
