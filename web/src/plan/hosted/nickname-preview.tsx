import { useAtomValue } from "jotai/react";

import type { Colour } from "@/plan/api/schema-live-presence";
import { assignColour } from "@/plan/live/colour-assign";
import { hueColour, hueInk, nameKey } from "@/plan/live/hue";
import { NO_COLOUR, PersonTag, RingedAvatar } from "@/plan/live/person-avatar";
import { presenceHereAtom } from "@/plan/live/presence-atoms";
import { serverInfoAtom, youAtom } from "@/plan/state/atoms";

/**
 * The colour `nickname` will wear in the roster once saved, or null for an empty one. It is the
 * server's own choice (`assignColour`) among the others in the feature this tab is in. Someone
 * whose colour was chosen for the same name (case and padding aside) keeps it, as on the server.
 * Away from a feature nobody else is known, so the preview is the name's colour among no one: it
 * differs from the roster only where someone present holds a colour near it.
 */
function useNicknameColour(nickname: string, ownId: string | undefined): Colour | null {
  const here = useAtomValue(presenceHereAtom);
  const key = nameKey(nickname);
  if (key === "") return null;
  const own = here.find(({ person, claude }) => person === ownId && !claude);
  if (own && nameKey(own.name) === key) return own.colour;
  const others = here.filter(({ person, claude }) => person !== ownId && !claude);
  return assignColour(
    others.map(({ colour }) => colour),
    nickname,
  );
}

/**
 * Your colour on the name tag: the avatar's face filled with the colour you will wear, as a
 * pointer's name chip is, with the initials in the theme's ink for it. The roster draws the same
 * colour as a ring, so the caption names the colour and does not claim the roster's look.
 */
export function NicknamePreview({ nickname }: { nickname: string }) {
  const server = useAtomValue(serverInfoAtom);
  const person = (useAtomValue(youAtom) ?? server?.you)?.person;
  const colour = useNicknameColour(nickname, person?.id);
  const shown = { id: person?.id ?? "", display_name: nickname || "?", avatar: person?.avatar };
  return (
    <div className="nickname-preview">
      <PersonTag
        avatar={
          <RingedAvatar
            person={shown}
            colour={colour ? hueColour(colour) : NO_COLOUR}
            ink={colour ? hueInk(colour) : undefined}
            size={44}
          />
        }
        name={nickname || <span className="nickname-preview-empty">Your nickname</span>}
      >
        <span className="nickname-preview-caption">Your colour.</span>
      </PersonTag>
    </div>
  );
}
