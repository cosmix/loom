import { atom } from "jotai";
import { useAtomValue, useSetAtom } from "jotai/react";
import { useState } from "react";

import { Button } from "@/components/ui/button";
import type { HostedView, PersonView } from "@/plan/api/schema";
import { Untrusted } from "@/plan/chat/visible-controls";
import { Popover, PopoverContent, PopoverTrigger } from "@/plan/header/popover";
import { initials } from "@/plan/header/presence";
import { serverInfoAtom, youAtom } from "@/plan/state/atoms";

export const nicknameDialogOpenAtom = atom(false);

function PersonAvatar({ person }: { person: PersonView }) {
  const [failed, setFailed] = useState(false);
  return (
    <span className="plan-avatar plan-avatar-more shrink-0" aria-hidden="true">
      {person.avatar && !failed ? (
        <img
          src={person.avatar}
          alt=""
          referrerPolicy="no-referrer"
          className="size-full rounded-full object-cover"
          onError={() => setFailed(true)}
        />
      ) : (
        initials(person.display_name)
      )}
    </span>
  );
}

function AccountActions({
  hosted,
  onChangeNickname,
}: {
  hosted: HostedView;
  onChangeNickname: () => void;
}) {
  return (
    <ul className="flex flex-col gap-1">
      {hosted.open && (
        <li>
          <Button
            type="button"
            variant="ghost"
            data-look="quiet"
            className="plan-button"
            onClick={onChangeNickname}
          >
            Change nickname
          </Button>
        </li>
      )}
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
  if (!server?.hosted || !you?.person) return null;

  const person = you.person;
  const changeNickname = () => {
    setOpen(false);
    onChangeNickname?.();
    setNicknameDialogOpen(true);
  };

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <Button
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
      <PopoverContent data-loom-plan aria-label="Account">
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
        <AccountActions hosted={server.hosted} onChangeNickname={changeNickname} />
      </PopoverContent>
    </Popover>
  );
}
