import { createStore } from "jotai/vanilla";
import { expect, it } from "vitest";

import type { LivePresenceEntry } from "@/plan/api/schema-live-presence";
import { presentPeopleAtom } from "@/plan/members/presence";
import { roleFeatureAtom } from "@/plan/members/role-atoms";

import { colourOf, hashIndex } from "./palette";
import {
  anchorsByFeatureAtom,
  followersAtom,
  followTargetAtom,
  handlePresenceList,
  personColour,
  presenceByFeatureAtom,
  presenceRouteFeatureAtom,
} from "./presence-atoms";

function entry(person: string, index: number, away = false): LivePresenceEntry {
  return {
    person,
    name: person,
    role: "editor",
    slot: index,
    sharing: false,
    claude: false,
    colour: { index },
    location: { kind: "page", label: "Product overview" },
    away,
  };
}

it("keeps only the active feature's presence and anchors after navigation", () => {
  const store = createStore();
  store.set(presenceRouteFeatureAtom, "alpha");
  const alpha = {
    type: "live_presence" as const,
    event: "presence_list" as const,
    feature: "alpha",
    entries: [entry("p-bo", 4)],
  };
  handlePresenceList(store, alpha);
  handlePresenceList(store, {
    type: "live_presence",
    event: "anchors",
    feature: "alpha",
    anchors: [[2, "doc:alpha/section_01.md"]],
  });
  const betaAnchors = new Map([[3, "doc:beta/index.md"]]);
  handlePresenceList(store, {
    type: "live_presence",
    event: "anchors",
    feature: "beta",
    anchors: [...betaAnchors],
  });

  store.set(presenceRouteFeatureAtom, "beta");
  expect(store.get(presenceByFeatureAtom).has("alpha")).toBe(false);
  expect(store.get(anchorsByFeatureAtom)).toEqual(new Map([["beta", betaAnchors]]));

  const cy = entry("p-cy", 7);
  handlePresenceList(store, { ...alpha, feature: "beta", entries: [cy] });
  handlePresenceList(store, alpha);
  expect(store.get(presenceByFeatureAtom)).toEqual(new Map([["beta", [cy]]]));

  store.set(presenceRouteFeatureAtom, null);
  handlePresenceList(store, { ...alpha, feature: "beta", entries: [cy] });
  expect(store.get(presenceByFeatureAtom).size).toBe(0);
  expect(store.get(anchorsByFeatureAtom).size).toBe(0);
});

it("test_presence_lists_scope_role_marks_and_keep_away_people", () => {
  const store = createStore();
  store.set(roleFeatureAtom, "alpha");
  const ada = entry("p-ada", 4, true);
  const claude = { ...entry("", 0), claude: true };
  handlePresenceList(store, {
    type: "live_presence",
    event: "presence_list",
    feature: "alpha",
    entries: [ada, claude],
  });
  expect(store.get(presentPeopleAtom)).toEqual(new Set([ada.person]));
  handlePresenceList(store, {
    type: "live_presence",
    event: "presence_list",
    feature: "beta",
    entries: [entry("p-bo", 2)],
  });
  expect(store.get(presentPeopleAtom)).toEqual(new Set([ada.person]));
  expect(store.get(presenceByFeatureAtom).get("alpha")).toEqual([ada, claude]);
  expect(personColour("alpha", ada.person)).toBe("var(--live-colour-4)");
  expect(personColour("alpha", ada.person, "dark")).toBe(colourOf(4, "dark"));
  expect(personColour("beta", ada.person, "light")).toBe(colourOf(hashIndex(ada.person), "light"));

  store.set(roleFeatureAtom, null);
  expect(store.get(presentPeopleAtom).size).toBe(0);
  handlePresenceList(store, {
    type: "live_presence",
    event: "presence_list",
    feature: "alpha",
    entries: [ada],
  });
  expect(store.get(presentPeopleAtom).size).toBe(0);
});

it("test_presence_events_merge_anchors_and_scope_follow_state", () => {
  const store = createStore();
  store.set(roleFeatureAtom, "alpha");
  handlePresenceList(store, {
    type: "live_presence",
    event: "anchors",
    feature: "alpha",
    anchors: [
      [2, "doc:a"],
      [4, "doc:b"],
    ],
  });
  handlePresenceList(store, {
    type: "live_presence",
    event: "anchors",
    feature: "alpha",
    anchors: [[4, "doc:c"]],
  });
  handlePresenceList(store, {
    type: "live_presence",
    event: "anchors",
    feature: "beta",
    anchors: [[4, "doc:d"]],
  });
  expect(store.get(anchorsByFeatureAtom).get("alpha")).toEqual(
    new Map([
      [2, "doc:a"],
      [4, "doc:c"],
    ]),
  );
  expect(store.get(anchorsByFeatureAtom).get("beta")?.get(4)).toBe("doc:d");

  handlePresenceList(store, {
    type: "live_presence",
    event: "following",
    feature: "alpha",
    count: 1,
    names: ["Ada"],
  });
  handlePresenceList(store, {
    type: "live_presence",
    event: "follow",
    feature: "alpha",
    target: "p-bo",
  });
  handlePresenceList(store, {
    type: "live_presence",
    event: "follow",
    feature: "beta",
    target: null,
  });
  expect(store.get(followersAtom)).toEqual({ count: 1, names: ["Ada"] });
  expect(store.get(followTargetAtom)).toBe("p-bo");
  store.set(roleFeatureAtom, "beta");
  expect(store.get(followTargetAtom)).toBeNull();
  expect(store.get(followersAtom)).toEqual({ count: 0, names: [] });
});
