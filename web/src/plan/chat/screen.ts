import { atom } from "jotai";

/** What the routed screen is about. Both null: a screen no feature or plan owns. */
export type Screen = { feature: string | null; plan: string | null };

/**
 * The routed screen, written by `ScreenSync`. Null outside a router (help samples, a bare
 * composer): such a mount has no screen to disagree with, so it shows the session it is given.
 * A leaf module: `room-model` reads it, and `session-home` reaches `room-model` through `model`.
 */
export const screenAtom = atom<Screen | null>(null);
