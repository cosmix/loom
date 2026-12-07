import { atom } from "jotai/vanilla";

import { z } from "@/api/zod";
import type { LivePresenceEntry, LivePresenceMessage } from "@/plan/api/schema-live-presence";
import { projectPref } from "@/plan/chat/prefs";
import { presentPeopleAtom } from "@/plan/members/presence";
import { roleFeatureAtom } from "@/plan/members/role-atoms";
import type { Store } from "@/state/store";

import { colourOf, hashIndex, PALETTE } from "./palette";

import { sendPresence } from "./presence-sender";

export { sendPresence };

export const presenceByFeatureAtom = atom<ReadonlyMap<string, readonly LivePresenceEntry[]>>(
  new Map(),
);
export const anchorsByFeatureAtom = atom<ReadonlyMap<string, ReadonlyMap<number, string>>>(
  new Map(),
);
export const followTargetAtom = atom<string | null>(null);
/**
 * A follow that the server moved to another feature: the follower navigates there, keeps its
 * target through that navigation, and asks to follow again once its own presence list for the
 * new feature arrives.
 */
export const followMoveAtom = atom<{ target: string; feature: string } | null>(null);
/**
 * The target of a follow request the server has not answered yet (`null` inside it: an unfollow),
 * `null` when none is waiting. A `follow_moved` frame for the person followed before that request
 * can still arrive; it is ignored, or the tab would navigate to and follow the old target again.
 */
export const pendingFollowAtom = atom<{ target: string | null } | null>(null);
const NO_FOLLOWERS = { count: 0, names: [] };
export const followersAtom = atom<{ count: number; names: readonly string[] }>(NO_FOLLOWERS);

export const showOthersPointersAtom = projectPref("show-others-pointers", true, z.boolean());
export const shareMyPointerAtom = projectPref("share-my-pointer", true, z.boolean());

/** The sender also covers feature documents opened outside the feature layout. */
export const presenceRouteFeatureAtom = atom<string | null | undefined>(undefined);

const currentFeatureAtom = atom((get) => {
  const feature = get(presenceRouteFeatureAtom);
  return feature === undefined ? get(roleFeatureAtom) : feature;
});

const watching = new WeakSet<Store>();
// The planner tab uses one store, including for synchronous colour lookups.
let colourStore: WeakRef<Store> | undefined;

function retainFeature<Value>(entries: ReadonlyMap<string, Value>, feature: string | null) {
  return new Map([...entries].filter(([key]) => key === feature));
}

function clearPresenceOnNavigation(store: Store) {
  if (watching.has(store)) return;
  watching.add(store);
  store.sub(currentFeatureAtom, () => {
    const feature = store.get(currentFeatureAtom);
    store.set(presenceByFeatureAtom, (previous) => retainFeature(previous, feature));
    store.set(anchorsByFeatureAtom, (previous) => retainFeature(previous, feature));
    store.set(presentPeopleAtom, new Set());
    const move = store.get(followMoveAtom);
    if (move?.feature !== feature || move.target !== store.get(followTargetAtom)) {
      store.set(followTargetAtom, null);
      store.set(followMoveAtom, null);
    }
    store.set(followersAtom, NO_FOLLOWERS);
    store.set(pendingFollowAtom, null);
  });
}

export function handlePresenceList(store: Store, msg: LivePresenceMessage): void {
  clearPresenceOnNavigation(store);
  const { feature } = msg;
  const current = store.get(currentFeatureAtom) === feature;
  switch (msg.event) {
    case "presence_list": {
      if (!current) return;
      colourStore = new WeakRef(store);
      const people = new Map(msg.entries.map((entry) => [entry.person, entry]));
      store.set(presenceByFeatureAtom, new Map([[feature, [...people.values()]]]));
      const ids = new Set<string>();
      for (const { person, claude } of people.values()) {
        if (person && !claude) ids.add(person);
      }
      store.set(presentPeopleAtom, ids);
      resumeMovedFollow(store, feature);
      break;
    }
    case "anchors":
      store.set(anchorsByFeatureAtom, (previous) => {
        const table = new Map(previous.get(feature));
        for (const [id, key] of msg.anchors) table.set(id, key);
        return new Map(previous).set(feature, table);
      });
      break;
    case "following":
      if (current) store.set(followersAtom, { count: msg.count, names: msg.names });
      break;
    case "follow":
      if (!current) break;
      store.set(followTargetAtom, msg.target);
      store.set(pendingFollowAtom, null);
      if (msg.target === null) store.set(followMoveAtom, null);
      break;
    case "follow_moved": {
      const asked = store.get(pendingFollowAtom);
      const superseded = asked !== null && asked.target !== msg.target;
      if (current && !superseded && msg.target === store.get(followTargetAtom)) {
        store.set(followMoveAtom, { target: msg.target, feature: msg.to_feature });
      }
      break;
    }
  }
}

/** The server relays views to followers it knows in this feature, so follow again from here. */
function resumeMovedFollow(store: Store, feature: string): void {
  const move = store.get(followMoveAtom);
  if (move?.feature !== feature) return;
  store.set(followMoveAtom, null);
  if (store.get(followTargetAtom) !== move.target) return;
  sendPresence(store, { type: "live_presence", command: "follow", target: move.target });
}

export function personColour(feature: string, personId: string, theme?: "light" | "dark"): string {
  const entries = colourStore?.deref()?.get(presenceByFeatureAtom).get(feature);
  const index =
    entries?.find(({ person }) => person === personId)?.colour.index ?? hashIndex(personId);
  if (theme) return colourOf(index, theme);
  // Match colourOf's wrapping for indices beyond the currently defined palette.
  const cssIndex = index < PALETTE.length ? index : 1 + ((index - 1) % (PALETTE.length - 1));
  return `var(--live-colour-${cssIndex})`;
}
