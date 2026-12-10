import { atom } from "jotai/vanilla";

import { canAuthorAtom } from "@/plan/state/atoms";
import { roomAudienceAtom } from "./room-audience";

/**
 * Whether this is a solo browser that does not hold authoring: a room's write controls are not
 * drawn for it. A hosted planner gates them by role, so this is false there.
 */
export const soloReadOnlyAtom = atom(
  (get) => get(roomAudienceAtom) === "claude" && !get(canAuthorAtom),
);
