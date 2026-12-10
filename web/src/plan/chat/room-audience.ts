import { atom } from "jotai/vanilla";

import { serverInfoAtom, youAtom } from "@/plan/state/atoms";

/** "people": a hosted chat, read by everyone on the feature. "claude": a solo chat. */
export const roomAudienceAtom = atom<"people" | "claude">((get) =>
  get(serverInfoAtom)?.hosted ? "people" : "claude",
);

/**
 * The id room code compares authors and askers with: the person id on a hosted planner, "local"
 * on a solo one.
 */
export const readerIdAtom = atom<string | null>((get) =>
  get(roomAudienceAtom) === "people" ? (get(youAtom)?.person?.id ?? null) : "local",
);
