import { atom } from "jotai/vanilla";

export const presentPeopleAtom = atom<ReadonlySet<string>>(new Set<string>());
